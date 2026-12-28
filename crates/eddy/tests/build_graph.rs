use eddy::{BuildError, Environment};
use eddy_core::graph::{Graph, Node, NodeId, NodeKind};
use eddy_core::sink::Sink;
use eddy_core::source::Source;

struct Numbers;
impl Source for Numbers {
    type Item = u64;
}

struct Print;
impl Sink<u64> for Print {}

#[test]
fn a_source_and_a_sink_make_two_connected_nodes() {
    let env = Environment::new();
    let numbers = env.from_source("numbers", Numbers);
    numbers.sink_to("print", Print);

    let expected = Graph {
        nodes: vec![
            Node {
                name: "numbers".to_string(),
                kind: NodeKind::Source,
                inputs: vec![],
            },
            Node {
                name: "print".to_string(),
                kind: NodeKind::Sink,
                inputs: vec![NodeId(0)],
            },
        ],
    };
    assert_eq!(env.build(), Ok(expected));
}

#[test]
fn build_fails_when_the_job_is_empty() {
    let env = Environment::new();

    assert_eq!(env.build(), Err(BuildError::Empty));
}

#[test]
fn build_fails_when_a_stream_has_no_sink() {
    let env = Environment::new();
    env.from_source("numbers", Numbers);

    assert_eq!(
        env.build(),
        Err(BuildError::UnreadStream("numbers".to_string()))
    );
}
