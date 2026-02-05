# Octopii Distributed Redis Clone

A distributed, Redis-like key-value store built using the [Octopii](https://github.com/octopii-rs/octopii) "Distributed Systems Kernel". This project demonstrates how to implement a replicated state machine with Raft consensus in Rust.

## Features
- **SET / GET / DEL**: Basic Redis-style key-value operations.
- **Raft Consensus**: All operations are replicated across a cluster of nodes.
- **Dynamic Membership**: Add new nodes to the cluster at runtime.
- **Interactive REPL**: A built-in command-line interface for each node.
- **Automatic Snapshots**: Efficient log compaction and fast catch-up for new nodes.

## Prerequisites
- Rust and Cargo installed.
- Access to the Octopii repository (linked in `Cargo.toml`).

## Usage

### 1. Build the project
```bash
cargo build
```

### 2. Start a Cluster
To simulate a 3-node cluster locally, open three terminal windows:

**Terminal 1 (Node 1 - Initial Leader)**
```bash
cargo run -- 1 5001
```

**Terminal 2 (Node 2 - Follower)**
```bash
cargo run -- 2 5002 127.0.0.1:5001
```

**Terminal 3 (Node 3 - Follower)**
```bash
cargo run -- 3 5003 127.0.0.1:5001
```

### 3. Form the Cluster
On **Node 1**, use the `ADD_NODE` command to invite the other nodes into the voting membership:
```text
node1 (LEADER)> ADD_NODE 2 127.0.0.1:5002
node1 (LEADER)> ADD_NODE 3 127.0.0.1:5003
```

### 4. Test Replication
Now you can perform operations on the leader and verify them on followers:
```text
node1 (LEADER)> SET greeting "Hello distributed world"
node2 (FOLLOWER)> GET greeting
```

## Available Commands
- `SET <key> <value>`: Store a value.
- `GET <key>`: Retrieve a value.
- `DEL <key>`: Remove a key.
- `ADD_NODE <node_id> <addr>`: (Leader only) Add a new node to the cluster.
- `exit` or `quit`: Shut down the node.

## Architecture
- **State Machine**: Uses `RwLock<HashMap<String, String>>` protected by Octopii's `StateMachineTrait`.
- **Durability**: Uses Octopii's Write-Ahead Log (WAL) for persistent storage.
- **Networking**: Encrypted QUIC transport via the Octopii runtime.
