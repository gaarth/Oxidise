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

#include <algorithm>
#include <iostream>
#include <map>
#include <optional>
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

const clang::ValueDecl* allocation_target(clang::ASTContext& context, const clang::CallExpr& call) {
  clang::DynTypedNode node = clang::DynTypedNode::create(call);
  for (;;) {
    auto parents = context.getParents(node);
    if (parents.size() != 1) {
      return {};
    }
    const auto& parent = parents[0];
    if (const auto* declaration = parent.get<clang::VarDecl>()) {
      if (declaration->getType()->isPointerType() && declaration->getInit() == node.get<clang::Expr>()) {
        return declaration;
      }
      return {};
    }
    if (const auto* assignment = parent.get<clang::BinaryOperator>()) {
      if (assignment->getOpcode() == clang::BO_Assign && assignment->getRHS() == node.get<clang::Expr>()) {
        const auto* target = llvm::dyn_cast<clang::DeclRefExpr>(assignment->getLHS()->IgnoreParenImpCasts());
        if (target && target->getType()->isPointerType()) {
          return target->getDecl();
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
    clang::CFG::BuildOptions options;
    options.setAllAlwaysAdd();
    auto cfg = clang::CFG::buildCFG(function, function->getBody(), &context_, options);
    write_cfg(cfg.get());
    out_ << "],\"macro_chain\":[";
    bool expanded = write_macro_chain(function->getLocation());
    out_ << "],\"expanded\":" << (expanded ? "true" : "false");
    out_ << ",\"calls\":[";
    write_calls(function);
    out_ << "],\"pointers\":[";
    write_pointers(function);
    out_ << "],\"source_facts\":[";
    write_source_facts(function, cfg.get());
    out_ << "]}";
  }

  void write_cfg(const clang::CFG* cfg) {
    if (!cfg) {
      return;
    }
    bool first = true;
    std::vector<const clang::CFGBlock*> ordered{&cfg->getEntry()};
    for (const auto* block : *cfg) {
      if (block != &cfg->getEntry()) {
        ordered.push_back(block);
      }
    }
    for (const auto* block : ordered) {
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

  static const clang::ValueDecl* reference(const clang::Expr* expr) {
    if (const auto* ref = llvm::dyn_cast_or_null<clang::DeclRefExpr>(
            expr ? expr->IgnoreParenImpCasts() : nullptr)) {
      return ref->getDecl();
    }
    return nullptr;
  }

  void write_declaration(const clang::ValueDecl* decl) {
    if (!decl) {
      out_ << "null";
      return;
    }
    decl = llvm::cast<clang::ValueDecl>(decl->getCanonicalDecl());
    out_ << "{\"name\":\"";
    json_escape(out_, decl->getName());
    out_ << "\",\"location\":";
    write_location(decl->getLocation());
    out_ << '}';
  }

  const clang::ValueDecl* loop_length(const clang::ArraySubscriptExpr* access,
                                      const clang::ValueDecl* index) {
    if (!index) {
      return nullptr;
    }
    auto current = clang::DynTypedNode::create(*access);
    for (;;) {
      auto parents = context_.getParents(current);
      if (parents.size() != 1) {
        return nullptr;
      }
      if (const auto* loop = parents[0].get<clang::ForStmt>()) {
        const auto* cond = loop->getCond();
        const auto* bound = llvm::dyn_cast_or_null<clang::BinaryOperator>(
            cond ? cond->IgnoreParenImpCasts() : nullptr);
        if (current.get<clang::Stmt>() == loop->getBody() && bound &&
            bound->getOpcode() == clang::BO_LT && reference(bound->getLHS()) == index) {
          return reference(bound->getRHS());
        }
      }
      current = parents[0];
    }
  }

  void write_source_facts(clang::FunctionDecl* function, const clang::CFG* cfg) {
    std::map<const clang::Stmt*, std::optional<unsigned>> blocks;
    std::map<const clang::Stmt*, const clang::CFGBlock*> conditions;
    if (cfg) {
      for (const auto* block : *cfg) {
        for (const auto& element : *block) {
          if (auto item = element.getAs<clang::CFGStmt>()) {
            auto [it, inserted] = blocks.try_emplace(item->getStmt(), block->getBlockID());
            if (!inserted && it->second != block->getBlockID()) {
              it->second.reset();
            }
          }
        }
        if (const auto* condition = block->getTerminatorCondition()) {
          conditions.try_emplace(condition, block);
          if (const auto* expr = llvm::dyn_cast<clang::Expr>(condition)) {
            conditions.try_emplace(expr->IgnoreParenImpCasts(), block);
          }
        }
      }
    }
    bool first = true;
    auto begin = [&](const clang::Stmt* stmt, clang::SourceLocation loc, const char* kind) {
      if (!first) {
        out_ << ',';
      }
      first = false;
      out_ << "{\"location\":";
      write_location(loc);
      out_ << ",\"block\":";
      if (auto it = conditions.find(stmt); it != conditions.end()) {
        out_ << "\"b" << it->second->getBlockID() << '"';
      } else if (auto it = blocks.find(stmt); it != blocks.end() && it->second) {
        out_ << "\"b" << *it->second << '"';
      } else {
        out_ << "null";
      }
      out_ << ",\"observation\":{\"kind\":\"" << kind << '"';
    };
    auto write_null_test = [&](const clang::Expr* expr, const clang::ValueDecl* pointer,
                               bool true_when_null) {
      if (!pointer || !pointer->getType()->isPointerType()) {
        return;
      }
      begin(expr, expr->getExprLoc(), "null_test");
      out_ << ",\"pointer\":";
      write_declaration(pointer);
      out_ << ",\"true_when_null\":" << (true_when_null ? "true" : "false");
      const auto found = conditions.find(expr);
      auto write_edge = [&](bool true_edge) {
        const auto* block = found != conditions.end() && found->second->succ_size() == 2
            ? (found->second->succ_begin() + (true_edge ? 0 : 1))->getReachableBlock()
            : nullptr;
        if (block) {
          out_ << "\"b" << block->getBlockID() << '"';
        } else {
          out_ << "null";
        }
      };
      out_ << ",\"true_edge\":";
      write_edge(true);
      out_ << ",\"false_edge\":";
      write_edge(false);
      out_ << "}}";
    };
    auto write_arithmetic = [&](const clang::Expr* expr, clang::QualType type, llvm::StringRef op) {
      begin(expr, expr->getExprLoc(), "arithmetic");
      out_ << ",\"operator\":\"";
      json_escape(out_, op);
      out_ << "\",\"type_name\":\"";
      json_escape(out_, type.getAsString());
      const auto* semantics = type->isUnsignedIntegerType() ? "unsigned" :
                              type->isSignedIntegerType() ? "signed" : "other";
      out_ << "\",\"arithmetic_type\":\"" << semantics << "\",\"bits\":";
      if (type->isIntegerType()) {
        out_ << context_.getIntWidth(type);
      } else {
        out_ << "null";
      }
      out_ << "}}";
    };

    auto write_escape = [&](const clang::Stmt* stmt, const clang::Expr* expr) {
      const auto* pointer = reference(expr);
      if (pointer && pointer->getType()->isPointerType()) {
        begin(stmt, expr->getExprLoc(), "escape");
        out_ << ",\"pointer\":";
        write_declaration(pointer);
        out_ << "}}";
      }
    };
    auto write_rebind = [&](const clang::Expr* expr, const clang::ValueDecl* pointer,
                            bool null) {
      if (pointer && pointer->getType()->isPointerType()) {
        begin(expr, expr->getExprLoc(), "rebind");
        out_ << ",\"pointer\":";
        write_declaration(pointer);
        out_ << ",\"null\":" << (null ? "true" : "false") << "}}";
      }
    };
    for (unsigned index = 0; index < function->getNumParams(); ++index) {
      const auto* parameter = function->getParamDecl(index);
      if (parameter->getType()->isPointerType()) {
        begin(nullptr, parameter->getLocation(), "parameter");
        out_ << ",\"index\":" << index << ",\"pointer\":";
        write_declaration(parameter);
        out_ << "}}";
      }
    }
    std::vector<const clang::Stmt*> pending{function->getBody()};
    while (!pending.empty()) {
      const auto* stmt = pending.back();
      pending.pop_back();
      if (!stmt) {
        continue;
      }
      if (const auto* call = llvm::dyn_cast<clang::CallExpr>(stmt)) {
        const auto* callee = call->getDirectCallee();
        const auto name = callee ? callee->getNameAsString() : std::string();
        begin(call, call->getExprLoc(), "call");
        out_ << ",\"callee\":";
        if (callee) {
          out_ << '"';
          json_escape(out_, name);
          out_ << '"';
        } else {
          out_ << "null";
        }
        out_ << ",\"result\":";
        write_declaration(name == "malloc" || name == "calloc" || name == "realloc"
                              ? allocation_target(context_, *call) : nullptr);
        out_ << ",\"pointers\":[";
        bool first_arg = true;
        for (const auto* arg : call->arguments()) {
          if (arg->getType()->isPointerType()) {
            if (!first_arg) {
              out_ << ',';
            }
            first_arg = false;
            write_declaration(reference(arg));
          }
        }
        out_ << "]}}";
      } else if (const auto* access = llvm::dyn_cast<clang::ArraySubscriptExpr>(stmt)) {
        const auto* index = reference(access->getIdx());
        begin(access, access->getExprLoc(), "index");
        out_ << ",\"buffer\":";
        write_declaration(reference(access->getBase()));
        out_ << ",\"index\":";
        write_declaration(index);
        out_ << ",\"length\":";
        write_declaration(loop_length(access, index));
        out_ << "}}";
      } else if (const auto* binary = llvm::dyn_cast<clang::BinaryOperator>(stmt)) {
        using namespace clang;
        switch (binary->getOpcode()) {
        case BO_Assign: {
          auto* lhs = reference(binary->getLHS());
          auto* rhs = binary->getRHS();
          if (auto* call = llvm::dyn_cast<CallExpr>(rhs->IgnoreParenCasts());
              !call || !call->getDirectCallee() ||
              (call->getDirectCallee()->getNameAsString() != "malloc" &&
               call->getDirectCallee()->getNameAsString() != "calloc" &&
               call->getDirectCallee()->getNameAsString() != "realloc") ||
              allocation_target(context_, *call) != lhs) {
            if (reference(rhs) != lhs || !lhs) {
              write_escape(stmt, rhs);
              const bool null = rhs->IgnoreParenImpCasts()->isNullPointerConstant(
                  context_, Expr::NPC_ValueDependentIsNotNull) != Expr::NPCK_NotNull;
              write_rebind(binary, lhs, null);
            }
          }
          break;
        }
        case BO_EQ:
        case BO_NE: {
          auto is_null = [&](const Expr* expr) {
            return expr->IgnoreParenImpCasts()->isNullPointerConstant(
                context_, Expr::NPC_ValueDependentIsNotNull) != Expr::NPCK_NotNull;
          };
          if (is_null(binary->getRHS())) {
            write_null_test(binary, reference(binary->getLHS()), binary->getOpcode() == BO_EQ);
          } else if (is_null(binary->getLHS())) {
            write_null_test(binary, reference(binary->getRHS()), binary->getOpcode() == BO_EQ);
          }
          break;
        }
        case BO_Mul: case BO_Div: case BO_Rem: case BO_Add: case BO_Sub:
        case BO_Shl: case BO_Shr: case BO_And: case BO_Xor: case BO_Or:
        case BO_MulAssign: case BO_DivAssign: case BO_RemAssign: case BO_AddAssign:
        case BO_SubAssign: case BO_ShlAssign: case BO_ShrAssign: case BO_AndAssign:
        case BO_XorAssign: case BO_OrAssign: {
          const auto* compound = llvm::dyn_cast<CompoundAssignOperator>(binary);
          if (compound) {
            write_rebind(binary, reference(binary->getLHS()), false);
          }
          write_arithmetic(binary, compound ? compound->getComputationResultType() : binary->getType(),
                           binary->getOpcodeStr());
          break;
        }
        default:
          break;
        }
      } else if (const auto* unary = llvm::dyn_cast<clang::UnaryOperator>(stmt)) {
        if (unary->getOpcode() == clang::UO_LNot) {
          write_null_test(unary, reference(unary->getSubExpr()), true);
        } else if (unary->isIncrementDecrementOp() || unary->getOpcode() == clang::UO_Minus ||
                   unary->getOpcode() == clang::UO_Not || unary->getOpcode() == clang::UO_Plus) {
          if (unary->isIncrementDecrementOp()) {
            write_rebind(unary, reference(unary->getSubExpr()), false);
          }
          write_arithmetic(unary, unary->getType(), clang::UnaryOperator::getOpcodeStr(unary->getOpcode()));
        }
      } else if (const auto* returned = llvm::dyn_cast<clang::ReturnStmt>(stmt)) {
        write_escape(stmt, returned->getRetValue());
      } else if (const auto* expr = llvm::dyn_cast<clang::Expr>(stmt);
                 expr && conditions.contains(expr)) {
        write_null_test(expr, reference(expr), false);
      }
      auto children = stmt->children();
      auto start = pending.size();
      pending.insert(pending.end(), children.begin(), children.end());
      std::reverse(pending.begin() + start, pending.end());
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
            if (const auto* binding = allocation_target(context, *call)) {
              target = binding->getNameAsString();
            }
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
