use std::cell::RefCell;
use std::marker::PhantomData;

use eddy_core::graph::{Graph, Node, NodeId, NodeKind};
use eddy_core::source::Source;
use thiserror::Error;

use crate::DataStream;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BuildError {
    #[error("the job has no source and no sink")]
    Empty,

    #[error("nothing reads the stream `{0}`: add a sink")]
    UnreadStream(String),
}

#[derive(Default)]
pub struct Environment {
    graph: RefCell<Graph>,
}

impl Environment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_source<S: Source>(&self, name: &str, _source: S) -> DataStream<'_, S::Item> {
        let node = self.add(Node {
            name: name.to_string(),
            kind: NodeKind::Source,
            inputs: vec![],
        });
        DataStream {
            env: self,
            node,
            item: PhantomData,
        }
    }

    pub fn build(self) -> Result<Graph, BuildError> {
        let graph = self.graph.into_inner();
        if graph.nodes.is_empty() {
            return Err(BuildError::Empty);
        }

        for (position, node) in graph.nodes.iter().enumerate() {
            let id = NodeId(position);
            let is_read = graph.nodes.iter().any(|other| other.inputs.contains(&id));
            if node.kind != NodeKind::Sink && !is_read {
                return Err(BuildError::UnreadStream(node.name.clone()));
            }
        }
        Ok(graph)
    }

    pub(crate) fn add(&self, node: Node) -> NodeId {
        self.graph.borrow_mut().add(node)
    }
}
