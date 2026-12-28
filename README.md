# Omega-Cube and MARP · Rust 0.4.0

**English** · [Español](README.es.md) · [Guide and mathematics](docs/ECOSYSTEM.md) · [Measurements](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTS.md) · [Audit and coverage](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/consolidated_review_report.md)

**Omega-Cube** retrieves evidence within a selected branch and verifies lineage before use. **MARP** routes English or Spanish requests and checks whether a set of model shards fits a declared memory budget. Both run locally in Rust. [Axioma-Omega](https://github.com/Ping-iop/Axion_Protocol) combines them with input rules, model inference, answer checks, a local API and a desktop interface.

## First run

```powershell
git clone https://github.com/Ping-iop/omega-cube-engine.git
cd omega-cube-engine
cargo build --locked --release --workspace
cargo test --locked --release --workspace
.\target\release\marp.exe "Surface gravity on Mars"
.\target\release\omega-cube.exe engine/fixtures/lab.json --query energy --scope PHYSICS.LAB
```

Look for `science` with the `ASTROPHYSICS` policy and a single graph hit `energy`. Both programs use English help by default. Pass `--lang es --help` for Spanish. Machine fields remain stable. These examples require no model or Python.

## What to use

- [MARP](engine/marp) provides local routing, optional classifier integration, tickets and cost planning. No-match and ties request review. Declared costs are separate from measured GPU memory.
- [Omega-Cube](engine/omega) provides bounded import, graph validation, scope filters, retrieval, Cube Move, provenance, research routines and a scoped MCP stdio interface. Files are plain text. Keep a backup. Never place personal memory in a repository.
- [Fixtures](engine/fixtures) include a deliberately excluded record and two bilingual sets. A direct marker lookup measures only that narrow task. The [transfer test](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTS.md) reports 29 correct decisions out of 52 for the local router, including eight correct abstentions.

## Python compatibility

The [previous guide](https://github.com/Ping-iop/omega-cube-engine/blob/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc/README.md) documents the Python system. Existing scripts remain in `omega_cube/` for installations using its imports, external embeddings, HNSW, service automation and historical experiments. The Rust interfaces have different admission, storage and retrieval semantics. Read the [migration guide](docs/ECOSYSTEM.md) before switching. This release leaves running services untouched.
