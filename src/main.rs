use anyhow::Result;
use bytes::Bytes;
use octopii::{Config, OctopiiNode, OctopiiRuntime, StateMachineTrait};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// A simple Redis-like state machine that supports SET, GET, and DEL.
struct RedisStateMachine {
    data: RwLock<HashMap<String, String>>,
}

impl RedisStateMachine {
    fn new() -> Self {
        Self {
            data: RwLock::new(HashMap::new()),
        }
    }
}

impl StateMachineTrait for RedisStateMachine {
    fn apply(&self, command: &[u8]) -> std::result::Result<Bytes, String> {
        let cmd_str =
            String::from_utf8(command.to_vec()).map_err(|e| format!("Invalid UTF-8: {}", e))?;

        let parts: Vec<&str> = cmd_str.split_whitespace().collect();
        if parts.is_empty() {
            return Err("Empty command".to_string());
        }

        match parts[0].to_uppercase().as_str() {
            "SET" => {
                if parts.len() < 3 {
                    return Err("Usage: SET <key> <value>".to_string());
                }
                let key = parts[1].to_string();
                let value = parts[2..].join(" ");
                self.data.write().unwrap().insert(key, value);
                Ok(Bytes::from("OK"))
            }
            "GET" => {
                if parts.len() < 2 {
                    return Err("Usage: GET <key>".to_string());
                }
                let key = parts[1];
                let data = self.data.read().unwrap();
                match data.get(key) {
                    Some(val) => Ok(Bytes::from(val.clone())),
                    None => Ok(Bytes::from("(nil)")),
                }
            }
            "DEL" => {
                if parts.len() < 2 {
                    return Err("Usage: DEL <key>".to_string());
                }
                let key = parts[1];
                self.data.write().unwrap().remove(key);
                Ok(Bytes::from("OK"))
            }
            _ => Err(format!("Unknown command: {}", parts[0])),
        }
    }

    fn snapshot(&self) -> Vec<u8> {
        let data = self.data.read().unwrap();
        bincode::serialize(&*data).unwrap_or_default()
    }

    fn restore(&self, data: &[u8]) -> std::result::Result<(), String> {
        let new_data: HashMap<String, String> = bincode::deserialize(data)
            .map_err(|e| format!("Failed to deserialize snapshot: {}", e))?;
        *self.data.write().unwrap() = new_data;
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 3 {
        eprintln!(
            "Usage: {} <node_id> <port> [peer_addr1] [peer_addr2] ...",
            args[0]
        );
        eprintln!("Example: {} 1 5001", args[0]);
        eprintln!("Example: {} 2 5002 127.0.0.1:5001", args[0]);
        std::process::exit(1);
    }

    let node_id: u64 = args[1].parse().expect("Invalid node ID");
    let port: u16 = args[2].parse().expect("Invalid port");
    let bind_addr = format!("127.0.0.1:{}", port).parse()?;

    let mut peers = Vec::new();
    for peer_str in &args[3..] {
        peers.push(peer_str.parse()?);
    }

    // Node 1 is the initial leader in this demo setup
    let is_initial_leader = node_id == 1;

    // 1. Initialize Octopii Runtime
    let runtime = OctopiiRuntime::new(4);

    // 2. Define configuration
    let config = Config {
        node_id,
        bind_addr,
        peers,
        wal_dir: format!("/tmp/octopii-data/node{}", node_id).into(),
        is_initial_leader,
        ..Default::default()
    };

    // 3. Create the custom state machine
    let state_machine = Arc::new(RedisStateMachine::new());

    // 4. Initialize and start the Octopii Node
    let node = OctopiiNode::new_with_state_machine(config, runtime, state_machine).await?;
    node.start().await?;

    println!("Redis-like node {} started on {}", node_id, bind_addr);

    if node_id == 1 {
        println!("--- Leader Node (Node 1) ready ---");
        println!("Example commands: SET key val, GET key, DEL key");
    } else {
        println!("--- Follower Node (Node {}) ready ---", node_id);
    }

    // Simple REPL for interactive testing
    use std::io::{self, Write};
    let stdin = io::stdin();
    let mut input = String::new();

    loop {
        let is_leader = node.is_leader().await;
        let status = if is_leader { "LEADER" } else { "FOLLOWER" };
        print!("node{} ({})> ", node_id, status);
        io::stdout().flush()?;
        input.clear();
        stdin.read_line(&mut input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "exit" || trimmed == "quit" {
            break;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        let cmd_upper = parts[0].to_uppercase();

        match cmd_upper.as_str() {
            "GET" => match node.query(trimmed.as_bytes()).await {
                Ok(resp) => println!("{}", String::from_utf8_lossy(&resp)),
                Err(e) => eprintln!("Error: {}", e),
            },
            "ADD_NODE" => {
                if parts.len() < 3 {
                    eprintln!("Usage: ADD_NODE <node_id> <addr>");
                    continue;
                }
                let target_id: u64 = parts[1].parse().unwrap();
                let target_addr: std::net::SocketAddr = parts[2].parse().unwrap();
                
                println!("Adding node {} as learner...", target_id);
                match node.add_learner(target_id, target_addr).await {
                    Ok(_) => {
                        println!("Promoting node {} to voter...", target_id);
                        match node.promote_learner(target_id).await {
                            Ok(_) => println!("Node {} added successfully!", target_id),
                            Err(e) => eprintln!("Promotion failed: {}", e),
                        }
                    }
                    Err(e) => eprintln!("Failed to add learner: {}", e),
                }
            }
            _ => match node.propose(trimmed.as_bytes().to_vec()).await {
                Ok(resp) => println!("{}", String::from_utf8_lossy(&resp)),
                Err(e) => eprintln!("Error: {}", e),
            },
        }
    }

    Ok(())
}
