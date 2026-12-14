use crate::resolved_socket_addr::ResolvedSocketAddr;

pub struct LincitationServiceParams {
    pub inference_server_address: ResolvedSocketAddr,
    pub model: String,
    pub temperature: f32,
}
