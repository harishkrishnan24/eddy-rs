use std::marker::PhantomData;

use eddy_core::graph::{Node, NodeId, NodeKind};
use eddy_core::sink::Sink;

use crate::Environment;

pub struct DataStream<'env, T> {
    pub(crate) env: &'env Environment,
    pub(crate) node: NodeId,
    pub(crate) item: PhantomData<T>,
}

impl<T> DataStream<'_, T> {
    pub fn sink_to(&self, name: &str, _sink: impl Sink<T>) {
        self.env.add(Node {
            name: name.to_string(),
            kind: NodeKind::Sink,
            inputs: vec![self.node],
        });
    }
}
