use oxidise_analysis::{EvidenceTier, analyse_function};
use oxidise_ir::{Function, PointerFact, PointerKind, SourceLocation};

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    true_positive: usize,
    false_positive: usize,
    false_negative: usize,
}

impl Counts {
    fn observe(&mut self, expected: Option<&str>, predicted: Option<&str>) {
        if expected.is_some() && expected == predicted {
            self.true_positive += 1;
        } else {
            self.false_positive += usize::from(predicted.is_some());
            self.false_negative += usize::from(expected.is_some());
        }
    }

    fn precision(&self) -> Option<f64> {
        ratio(self.true_positive, self.true_positive + self.false_positive)
    }

    fn recall(&self) -> Option<f64> {
        ratio(self.true_positive, self.true_positive + self.false_negative)
    }
}

fn ratio(numerator: usize, denominator: usize) -> Option<f64> {
    (denominator != 0).then(|| numerator as f64 / denominator as f64)
}

fn frontend_shaped_function(id: &str, pointer: &str, hint: &str) -> Function {
    Function {
        id: id.to_owned(),
        name: id.to_owned(),
        location: SourceLocation {
            file: "m14_pointer_labels.txt".to_owned(),
            line: 1,
            column: 1,
        },
        parameters: vec![],
        return_type: "int".to_owned(),
        blocks: vec![],
        macro_chain: vec![],
        memory_ops: vec![],
        pointers: vec![PointerFact {
            id: format!("{id}:{pointer}"),
            name: pointer.to_owned(),
            kind: PointerKind::Unknown,
            length_param: (hint != "-").then(|| hint.to_owned()),
        }],
        lifts: vec![],
        unsafe_blocks: vec![],
        source_facts: None,
    }
}

#[test]
fn labelled_pointer_fixture_reports_precision_and_recall() {
    let mut nullable = Counts::default();
    let mut pairing = Counts::default();

    for line in include_str!("../../../tests/fixtures/m14_pointer_labels.txt").lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let [id, pointer, accepts_null, length, hint, source] =
            line.split('|').collect::<Vec<_>>()[..]
        else {
            panic!("invalid labelled scenario: {line}");
        };
        assert!(matches!(accepts_null, "yes" | "no") && !source.is_empty());
        let facts = analyse_function(&frontend_shaped_function(id, pointer, hint));
        let nullability = facts
            .iter()
            .find(|fact| fact.requirement == "FR-ANA-004")
            .unwrap();
        nullable.observe(
            (accepts_null == "yes").then_some("nullable"),
            (nullability.tier == EvidenceTier::Heuristic).then_some("nullable"),
        );

        let buffer = facts
            .iter()
            .find(|fact| fact.requirement == "FR-ANA-005")
            .unwrap();
        let predicted = if buffer.tier == EvidenceTier::Heuristic {
            let prefix = format!("pointer {pointer} is paired with length parameter ");
            Some(buffer.summary.strip_prefix(&prefix).unwrap())
        } else {
            None
        };
        pairing.observe((length != "-").then_some(length), predicted);
    }

    eprintln!(
        "Labelled IR fixture: nullability {nullable:?}, precision {:?}, recall {:?}; buffer pairing {pairing:?}, precision {:?}, recall {:?}",
        nullable.precision(),
        nullable.recall(),
        pairing.precision(),
        pairing.recall()
    );
    assert_eq!(
        nullable,
        Counts {
            true_positive: 0,
            false_positive: 0,
            false_negative: 5,
        }
    );
    assert_eq!(nullable.precision(), None);
    assert_eq!(nullable.recall(), Some(0.0));
    assert_eq!(
        pairing,
        Counts {
            true_positive: 3,
            false_positive: 3,
            false_negative: 4,
        }
    );
    assert_eq!(pairing.precision(), Some(0.5));
    assert_eq!(pairing.recall(), Some(3.0 / 7.0));
}
