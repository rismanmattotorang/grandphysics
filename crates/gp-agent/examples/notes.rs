//! Shows what the assistant looks up before a small model reads a question:
//! `cargo run --release -p gp-agent --example notes -- "a question"`
fn main() {
    let tools = gp_mcp::Tools::new(".".into());
    for q in std::env::args().skip(1) {
        println!("{q}");
        for n in gp_agent::toolbox::evidence(&tools, &q, None) {
            println!("- {}", n.text);
        }
    }
}
