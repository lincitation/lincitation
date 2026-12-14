use anyhow::Result;
use clap::Parser;

use crate::cmd::handler::Handler;
use crate::parse_socket_addr::parse_socket_addr;
use crate::resolved_socket_addr::ResolvedSocketAddr;
use crate::server::lincitation_service::LincitationService;
use crate::server::lincitation_service_params::LincitationServiceParams;

#[derive(Parser)]
pub struct ServerCli {
    #[arg(short, long, value_parser = parse_socket_addr)]
    inference_server_address: ResolvedSocketAddr,

    #[arg(short, long)]
    model: String,

    #[arg(short, long)]
    temperature: f32,
}

impl Handler for ServerCli {
    async fn handle(&self) -> Result<()> {
        LincitationService::start(LincitationServiceParams {
            inference_server_address: self.inference_server_address.clone(),
            model: self.model.clone(),
            temperature: self.temperature,
        })
        .await;

        Ok(())
    }
}
