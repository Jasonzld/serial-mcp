use rmcp::transport;

pub fn stdio() -> (tokio::io::Stdin, tokio::io::Stdout) {
    transport::stdio()
}
