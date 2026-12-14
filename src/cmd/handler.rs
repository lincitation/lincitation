use std::future::Future;

use anyhow::Result;

pub trait Handler {
    fn handle(&self) -> impl Future<Output = Result<()>> + Send;
}
