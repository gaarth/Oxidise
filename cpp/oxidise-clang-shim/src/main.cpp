#include "clang/AST/ASTConsumer.h"
#include "clang/AST/ParentMapContext.h"
#include "clang/AST/RecursiveASTVisitor.h"
#include "clang/Analysis/CFG.h"
#include "clang/Frontend/CompilerInstance.h"
#include "clang/Frontend/FrontendAction.h"
#include "clang/Lex/Preprocessor.h"
#include "clang/Tooling/CommonOptionsParser.h"
#include "clang/Tooling/Tooling.h"

#include "llvm/Support/CommandLine.h"

#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace {

llvm::cl::OptionCategory ShimCategory("oxidise-clang-shim");

void json_escape(std::ostream& out, llvm::StringRef text) {
  for (char c : text) {
    switch (c) {
    case '\\':
      out << "\\\\";
      break;
    case '"':
      out << "\\\"";
      break;
    case '\n':
      out << "\\n";
      break;
    default:
      if (static_cast<unsigned char>(c) < 0x20) {
        out << ' ';
      } else {
        out << c;
      }
      break;
    }
  }
}

std::string allocation_target(clang::ASTContext& context, const clang::CallExpr& call) {
  clang::DynTypedNode node = clang::DynTypedNode::create(call);
  for (;;) {
    auto parents = context.getParents(node);
    if (parents.size() != 1) {
      return {};
    }
    const auto& parent = parents[0];
    if (const auto* declaration = parent.get<clang::VarDecl>()) {
      if (declaration->getType()->isPointerType() && declaration->getInit() == node.get<clang::Expr>()) {
        return declaration->getNameAsString();
      }
      return {};
    }
    if (const auto* assignment = parent.get<clang::BinaryOperator>()) {
      if (assignment->getOpcode() == clang::BO_Assign && assignment->getRHS() == node.get<clang::Expr>()) {
        const auto* target = llvm::dyn_cast<clang::DeclRefExpr>(assignment->getLHS()->IgnoreParenImpCasts());
        if (target && target->getType()->isPointerType()) {
          return target->getNameInfo().getAsString();
        }
      }
      return {};
    }
    if (const auto* cast = parent.get<clang::CastExpr>()) {
      if (!cast->getType()->isPointerType() || !cast->getSubExpr()->getType()->isPointerType()) {
        return {};
      }
    } else if (!parent.get<clang::ParenExpr>()) {
      return {};
    }
    node = parent;
  }
}

class IncludeGrab : public clang::PPCallbacks {
public:
  explicit IncludeGrab(std::vector<std::string>& includes) : includes_(includes) {}

  void InclusionDirective(clang::SourceLocation, const clang::Token&, llvm::StringRef file_name,
                          bool, clang::CharSourceRange, clang::OptionalFileEntryRef, llvm::StringRef,
                          llvm::StringRef, const clang::Module*, bool,
                          clang::SrcMgr::CharacteristicKind) override {
    includes_.push_back(file_name.str());
  }

private:
  std::vector<std::string>& includes_;
};

class Visitor : public clang::RecursiveASTVisitor<Visitor> {
public:
  Visitor(clang::ASTContext& context, clang::CompilerInstance& compiler, std::ostream& out)
      : context_(context), compiler_(compiler), out_(out) {}

  bool VisitFunctionDecl(clang::FunctionDecl* function) {
    if (!function->doesThisDeclarationHaveABody() || !function->isThisDeclarationADefinition() ||
        context_.getSourceManager().isInSystemHeader(function->getLocation())) {
      return true;
    }
    functions_.push_back(function);
    return true;
  }

  bool VisitRecordDecl(clang::RecordDecl* record) {
    if (!record->isThisDeclarationADefinition() || !record->isStruct() ||
        context_.getSourceManager().isInSystemHeader(record->getLocation())) {
      return true;
    }
    structs_.push_back(record);
    return true;
  }

  void write(llvm::StringRef path, const std::vector<std::string>& includes,
             const std::vector<std::string>& gnu_flags) {
    out_ << "{\"protocol_version\":\"1\",\"units\":[{\"path\":\"";
    json_escape(out_, path);
    out_ << "\",\"failure\":null,\"includes\":[";
    for (size_t i = 0; i < includes.size(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      out_ << '"';
      json_escape(out_, includes[i]);
      out_ << '"';
    }
    out_ << "],\"gnu_flags\":[";
    for (size_t i = 0; i < gnu_flags.size(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      out_ << '"';
      json_escape(out_, gnu_flags[i]);
      out_ << '"';
    }
    out_ << "],\"functions\":[";
    for (size_t i = 0; i < functions_.size(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      write_function(functions_[i]);
    }
    out_ << "],\"structs\":[";
    for (size_t i = 0; i < structs_.size(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      write_struct(structs_[i]);
    }
    out_ << "]}]}";
  }

private:
  void write_location(clang::SourceLocation loc) {
    auto& source_manager = context_.getSourceManager();
    loc = source_manager.getExpansionLoc(loc);
    auto presumed = source_manager.getPresumedLoc(loc);
    out_ << "{\"file\":\"";
    if (presumed.isValid()) {
      json_escape(out_, presumed.getFilename());
      out_ << "\",\"line\":" << presumed.getLine() << ",\"column\":" << presumed.getColumn();
    } else {
      out_ << "\",\"line\":1,\"column\":1";
    }
    out_ << '}';
  }

  void write_function(clang::FunctionDecl* function) {
    out_ << "{\"name\":\"";
    json_escape(out_, function->getName());
    out_ << "\",\"location\":";
    write_location(function->getLocation());
    out_ << ",\"parameters\":[";
    for (unsigned i = 0; i < function->getNumParams(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      auto* param = function->getParamDecl(i);
      out_ << "{\"name\":\"";
      json_escape(out_, param->getName());
      out_ << "\",\"type_name\":\"";
      json_escape(out_, param->getType().getAsString());
      out_ << "\"}";
    }
    out_ << "],\"return_type\":\"";
    json_escape(out_, function->getReturnType().getAsString());
    out_ << "\",\"blocks\":[";
    write_cfg(function);
    out_ << "],\"macro_chain\":[";
    bool expanded = write_macro_chain(function->getLocation());
    out_ << "],\"expanded\":" << (expanded ? "true" : "false");
    out_ << ",\"calls\":[";
    write_calls(function);
    out_ << "],\"pointers\":[";
    write_pointers(function);
    out_ << "]}";
  }

  void write_cfg(clang::FunctionDecl* function) {
    clang::CFG::BuildOptions options;
    auto cfg = clang::CFG::buildCFG(function, function->getBody(), &context_, options);
    if (!cfg) {
      return;
    }
    bool first = true;
    for (const clang::CFGBlock* block : *cfg) {
      if (!first) {
        out_ << ',';
      }
      first = false;
      out_ << "{\"id\":\"b" << block->getBlockID() << "\",\"successors\":[";
      bool first_succ = true;
      for (auto it = block->succ_begin(); it != block->succ_end(); ++it) {
        if (const clang::CFGBlock* succ = it->getReachableBlock()) {
          if (!first_succ) {
            out_ << ',';
          }
          first_succ = false;
          out_ << "\"b" << succ->getBlockID() << '"';
        }
      }
      out_ << "]}";
    }
  }

  bool write_macro_chain(clang::SourceLocation loc) {
    auto& source_manager = context_.getSourceManager();
    auto& preprocessor = compiler_.getPreprocessor();
    bool any = false;
    bool first = true;
    while (loc.isMacroID()) {
      if (!first) {
        out_ << ',';
      }
      first = false;
      any = true;
      out_ << "{\"name\":\"";
      json_escape(out_, preprocessor.getImmediateMacroName(loc));
      out_ << "\",\"location\":";
      write_location(source_manager.getImmediateMacroCallerLoc(loc));
      out_ << '}';
      loc = source_manager.getImmediateMacroCallerLoc(loc);
    }
    return any;
  }

  void write_calls(clang::FunctionDecl* function) {
    std::vector<std::pair<std::string, std::string>> calls;
    struct CallVisitor : clang::RecursiveASTVisitor<CallVisitor> {
      clang::ASTContext& context;
      std::vector<std::pair<std::string, std::string>>& calls;
      CallVisitor(clang::ASTContext& context, std::vector<std::pair<std::string, std::string>>& calls)
          : context(context), calls(calls) {}
      bool VisitCallExpr(clang::CallExpr* call) {
        if (auto* callee = call->getDirectCallee()) {
          std::string name = callee->getNameAsString();
          std::string target;
          if (name == "malloc" || name == "calloc" || name == "realloc") {
            target = allocation_target(context, *call);
          } else if (call->getNumArgs() > 0) {
            if (auto* ref = llvm::dyn_cast<clang::DeclRefExpr>(call->getArg(0)->IgnoreParenImpCasts())) {
              target = ref->getNameInfo().getAsString();
            }
          }
          calls.emplace_back(std::move(name), std::move(target));
        }
        return true;
      }
    } visitor(context_, calls);
    visitor.TraverseDecl(function);
    for (size_t i = 0; i < calls.size(); ++i) {
      if (i != 0) {
        out_ << ',';
      }
      out_ << "{\"callee\":\"";
      json_escape(out_, calls[i].first);
      out_ << "\",\"target\":\"";
      json_escape(out_, calls[i].second);
      out_ << "\"}";
    }
  }

  void write_pointers(clang::FunctionDecl* function) {
    bool first = true;
    for (unsigned i = 0; i < function->getNumParams(); ++i) {
      auto* param = function->getParamDecl(i);
      if (!param->getType()->isPointerType()) {
        continue;
      }
      if (!first) {
        out_ << ',';
      }
      first = false;
      out_ << "{\"name\":\"";
      json_escape(out_, param->getName());
      out_ << "\",\"length_param\":";
      std::string length;
      for (unsigned j = 0; j < function->getNumParams(); ++j) {
        auto other = function->getParamDecl(j)->getName().str();
        if (other == "len" || other == param->getName().str() + "_len") {
          length = other;
        }
      }
      if (length.empty()) {
        out_ << "null";
      } else {
        out_ << '"';
        json_escape(out_, length);
        out_ << '"';
      }
      out_ << '}';
    }
  }

  void write_struct(clang::RecordDecl* record) {
    out_ << "{\"name\":\"";
    json_escape(out_, record->getName());
    out_ << "\",\"location\":";
    write_location(record->getLocation());
    out_ << ",\"fields\":[";
    bool first = true;
    for (auto* field : record->fields()) {
      if (!first) {
        out_ << ',';
      }
      first = false;
      out_ << "{\"name\":\"";
      json_escape(out_, field->getName());
      out_ << "\",\"type_name\":\"";
      json_escape(out_, field->getType().getAsString());
      out_ << "\"}";
    }
    out_ << "]}";
  }

  clang::ASTContext& context_;
  clang::CompilerInstance& compiler_;
  std::ostream& out_;
  std::vector<clang::FunctionDecl*> functions_;
  std::vector<clang::RecordDecl*> structs_;
};

class Consumer : public clang::ASTConsumer {
public:
  Consumer(clang::CompilerInstance& compiler, llvm::StringRef path, std::string& json,
           std::vector<std::string>& includes)
      : compiler_(compiler), path_(path.str()), json_(json), includes_(includes) {
    compiler_.getPreprocessor().addPPCallbacks(std::make_unique<IncludeGrab>(includes_));
  }

  void HandleTranslationUnit(clang::ASTContext& context) override {
    std::ostringstream out;
    Visitor visitor(context, compiler_, out);
    visitor.TraverseDecl(context.getTranslationUnitDecl());
    std::vector<std::string> gnu;
    auto buffer = compiler_.getSourceManager().getBufferOrFake(
        compiler_.getSourceManager().getMainFileID());
    llvm::StringRef text = buffer.getBuffer();
    if (text.contains("__attribute__")) {
      gnu.push_back("__attribute__");
    }
    if (text.contains("goto *")) {
      gnu.push_back("computed_goto");
    }
    visitor.write(path_, includes_, gnu);
    json_ = out.str();
  }

private:
  clang::CompilerInstance& compiler_;
  std::string path_;
  std::string& json_;
  std::vector<std::string>& includes_;
};

class Action : public clang::ASTFrontendAction {
public:
  Action(std::string& json, std::vector<std::string>& includes) : json_(json), includes_(includes) {}

  std::unique_ptr<clang::ASTConsumer> CreateASTConsumer(clang::CompilerInstance& compiler,
                                                         llvm::StringRef file) override {
    return std::make_unique<Consumer>(compiler, file, json_, includes_);
  }

private:
  std::string& json_;
  std::vector<std::string>& includes_;
};

class Factory : public clang::tooling::FrontendActionFactory {
public:
  std::unique_ptr<clang::FrontendAction> create() override {
    return std::make_unique<Action>(json, includes);
  }

  std::string json;
  std::vector<std::string> includes;
};

}  // namespace

int main(int argc, const char** argv) {
  if (argc < 2 || std::string(argv[1]) == "--protocol-version") {
    std::cout << "1\n";
    return 0;
  }
  auto parsed = clang::tooling::CommonOptionsParser::create(argc, argv, ShimCategory);
  if (!parsed) {
    llvm::errs() << "FR-FE-001: " << llvm::toString(parsed.takeError()) << "\n";
    return 1;
  }
  clang::tooling::ClangTool tool(parsed->getCompilations(), parsed->getSourcePathList());
  Factory factory;
  int status = tool.run(&factory);
  if (status != 0) {
    return status;
  }
  std::cout << factory.json << "\n";
  return 0;
}
