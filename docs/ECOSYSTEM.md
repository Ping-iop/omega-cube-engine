# Axioma-Omega, Omega-Cube and MARP in Rust

[English](ECOSYSTEM.md) · [Español](ECOSISTEMA.md) · [Results](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/RESULTS.md) · [Audit](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/consolidated_review_report.md)

## What runs where

In **0.4.0**, MARP chooses a topic, Omega-Cube finds eligible records and Axioma checks the request and answer. Local inspection, routing, scoring and graph import run entirely in Rust. Only generation and the optional model classifier require a separate inference service. A graph is optional. The two public workspaces carry the same [engine](../engine) sources. The [Axioma workspace](https://github.com/Ping-iop/Axion_Protocol) also includes Studio, the HTTP API and model-file operations.

The standalone Python package remains available for previous installations. There is no automatic replacement of processes, databases or startup settings. The [previous engine](https://github.com/Ping-iop/omega-cube-engine/tree/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc) and [previous Axioma](https://github.com/Ping-iop/Axion_Protocol/tree/357197fc056ac5a8eacd09daee26e54be1459f60) provide rollback points.

## From a checkout of either project

```powershell
cargo build --locked --release --workspace --all-features
cargo test --locked --release --workspace --all-features
.\target\release\marp.exe "Surface gravity on Mars"
.\target\release\marp.exe "Surface gravity on Mars" --shards engine/fixtures/shards.json --budget-mib 768
.\target\release\omega-cube.exe engine/fixtures/lab.json --query energy --scope PHYSICS.LAB
.\target\release\omega-cube.exe engine/fixtures/lab.json --scope PHYSICS.LAB --query energy --assemble --threshold 0.1 --provenance
```

The expected routing label is `science`, the policy is `ASTROPHYSICS` and the planned shard is `science-local`. For the graph query the sole eligible ID is `energy`. The record `excluded` is a deliberate negative control. Use `--lang es` or `AXIOMA_LANG=es` for Spanish help. Protocol fields, error codes, identifiers and the original question retain their spelling.

## From the Axioma checkout

```powershell
.\target\release\axioma.exe route "Surface gravity on Mars" --cube engine/fixtures/lab.json --branch LAB --json
.\target\release\axioma.exe query "Surface gravity on Mars" --domain AUTO --cube engine/fixtures/lab.json --branch LAB --url http://127.0.0.1:8082 --json
.\target\release\axioma.exe serve --cube engine/fixtures/lab.json --branch LAB --port 8124
```

The first command previews `gravity` without opening a socket. The second requires a local llama.cpp server. Use `--domain CHEMISTRY` to pin a policy. Omit `--domain` for the pre-existing PHYSICS default in `query`. Use either `--marp-url` for the optional two-stage classifier or `--router` for the previous Axioma classifier. Both are explicit alternatives to `--domain` and accept only local URLs. In Studio, choose **Ask a model**, **AUTO · MARP**, **Open Omega-Cube**, set the branch and select **Preview route offline** before sending a question. The other memory option selects the independent Axioma store.

### Request order and outcomes

1. Check input length (1–65,536 UTF-8 bytes) and active policies. In automatic mode check all domains before classification. An input veto or recognized negation stops all provider traffic. Direct mode checks the specified domain.
2. Resolve a policy. Local MARP reads the question only. No-match and ties return `FLAGGED / route_review` with an empty answer. The optional model path first matches ordered keywords and otherwise uses the [prompt](../engine/marp/src/prompt.txt), 300 characters of question, a 12-label grammar, temperature zero and a maximum of 12 tokens. A failed classifier returns `router_failure`. A unique quantity subject can refine an inferred domain.
3. Read eligible records from the operator-selected branch. Optional graph context is limited to local generation. Treat the JSON lines as unverified input. Up to three of the first eight matches, each at most 2,048 serialized bytes, fit a total of 4,096 bytes including newlines. Oversized entries are skipped. The system instructions and separate store have their own budgets. No graph URLs are followed. Stored text may still influence a model. Review sensitive answers.
4. Generate only on request, then apply the normal output checks. `PREVIEW` and `APPROVED` exit 0, `FLAGGED` exits 1, invalid CLI input exits 2, `VETOED` exits 3, and a provider error exits 4. A preview carries no generated answer. `provider_calls` counts generation callbacks. `generation_http_attempts` counts sends, `classifier_calls` counts classifier sends and `embedding_calls` stays zero on this path. `cube_ids` lists selected records, separate from `memory_ids` and rule evidence. A valid lineage never certifies the factual accuracy of stored text.

## Import and operations

```powershell
.\target\release\omega-cube.exe old.json --out checked.json
.\target\release\omega-cube.exe old.json --quarantine --out isolated.json
.\target\release\omega-cube.exe checked.json --scope PHYSICS.LAB --ingest notes.txt --out with-notes.json
.\target\release\omega-cube.exe checked.json --scope PHYSICS.LAB --suggest ene
```

Use the second command only for pre-v4 paths with malformed segments. Check the quarantine count. The source is read-only. Each output must be new. A temporary sibling is flushed and published without replacing the destination. The serialized result is revalidated before publication. Rebuild indexes on every open. Keep originals and verify IDs before explicitly choosing a replacement. Memory files remain plain text.

- **Schema.** Object with `nodes` keyed by unique `node_id`, `axiom_ids` and optional `edges`. Versions absent, 0, 2, 3 and 4 are read. Other versions, duplicate JSON keys, dangling links, invalid types and inconsistent roots fail. See [example](../engine/fixtures/lab.json) and [validator](../engine/omega/src/lib.rs). The 16 MiB limit, 50,000 nodes, 200,000 typed edges, 32 paths per node, 32 coordinates and 65,536 bytes per content item all apply together. Coordinates and confidence lie in [0,1]. The six gray scores use percentages. Extension fields are retained as data.
- **Scope.** Uppercase dot-separated path segments. Slash is a legacy separator. Empty segments fail. `D.LAB` includes `D.LAB.A` and excludes `D.LAB2`. Every path of the node and its full lineage must match. Quarantine retains malformed original paths outside the index of eligible results. Unverified paragraphs ingested as `SESSION` have zero confidence. Never auto-promote model outputs to axioms.
- **Edges.** `HIERARCHICAL` edges must form a DAG. Reciprocal associations are allowed. Typed endpoint checks cover `ASSOCIATION`, `CAUSAL`, `SUMMARY_OF` and `TEMPORAL`. Add a node with `--add` and a JSON object. Use two `--associate` options for a reciprocal pair. Both require `--out`.
- **Tools.** Start `omega-cube.exe engine/fixtures/lab.json --stdio --scope PHYSICS.LAB` for newline-delimited MCP JSON-RPC. The six default tools cover query, multi-topic search, pattern assembly, stats, lineage and diffusion. Passing a fresh `--out` also enables staged learning and association. Close standard input cleanly to publish. An interrupted session has no guaranteed output. Clients cannot choose files or branches. This adapter has narrower arguments than the Python service. Test host compatibility before switching.

## Mathematics and numerical limits

**MARP.** Normalize case and remove combining marks. For distinct whole keyword hits $h_d$ in domain $d$, $k_d=h_d/\max(1,\max_j h_j)$. The [router](../engine/marp/src/lib.rs) also recognizes an arithmetic cue and a database phrase and discounts an ambiguous writing instruction. The local path uses $k_d$. Callers of the library may supply validated scoped support $g_d\in[0,1]$. Aliases merge by maximum. With positive support the score is $0.4k_d+0.6g_d$. No positive evidence or an absolute difference below $10^{-9}$ between the two highest scores requires review. These are ranking weights, not probabilities. `math` maps to `MATHEMATICS`, `code` to `COMPUTER_SCIENCE`, `engineering` to `ENGINEERING_CAMERA`, `medical` to `BIOLOGY_HUMAN` and `science` to `PHYSICS` with astronomy and water/chemistry cues selecting `ASTROPHYSICS` or `CHEMISTRY`. Remaining topics use `GENERAL`. A routing label does not guarantee an active rule.

Optional uncertainty uses $p_i=\exp((z_i-\max z)/T)/\sum_j\exp((z_j-\max z)/T)$ with $T>0$, and $H=-\sum_{p_i>0}p_i\ln(p_i)/\ln n$ for $n>1$, zero for one class. The maximum shift preserves ratios and prevents exponential overflow. This diagnostic is separate from routing.

**Admission.** On unique enabled shards $S$, require known positive costs $c_i$ in MiB, checked integer addition and $\sum_{i\in S}c_i\le B$. A zero budget admits no positive allocation. Prioritize matching capabilities, higher priority and lower cost. Optional prefetch uses the most frequent next topic if it also fits. A refusal preserves the previous plan. Wrapper, native and hybrid are metadata. GPU residency and model startup are external.

**Lineage.** For depth $d=|L|-1$, use $s=\min(s_{\rm stored},0.7^d)$ with missing stored saturation equal to one. A registered root may omit its chain. Other nodes require an explicit chain with unique IDs, valid prefixes from the root and the node as terminal. Multiple registered parents with no single hue origin and an explicit saturation use a conservative depth equal to the number of parents. Every ancestor must pass. Require $d\le4$, $s\ge0.24$ and confidence at least 0.3. At depth four $s\le0.2401$. At five $s\le0.16807$. The old mapping's 0.85 differs from the [running Python constant](https://github.com/Ping-iop/omega-cube-engine/blob/0c07de9c696332ad87196e5c19bf99b2b5fd2ecc/omega_cube/color_chain.py). The assembly gate accepts all eligible IDs, flags a partial set and vetoes an empty or entirely ineligible set. Circular hue is $\arg\sum_j w_j e^{i\theta_j}$, undefined if the magnitude is at most $10^{-12}$.

**Evidence.** In order of factuality, relevance, recency, coherence, provenance and specificity, $G=(35f+25r+10t+15c+10p+5s)/10000$ with values in [0,100]. Missing components use 50. Without a profile use confidence $C$. The weights sum to 100, so $G\in[0,1]$. Quality is $Q=C G s_{\rm lineage}$. Report these as configured features.

**Retrieval.** A 256-bin signed feature hash adds unigrams, adjacent bigrams and primary hierarchy terms once. The last MD5 byte chooses a bin, the last SHA-1 bit chooses the sign. This is an indexing convention. L2-normalize nonzero vectors. Let $v$ be the query/document dot product and $u$ the fraction of distinct normalized query terms found in the document. With $b=0.70u+0.30\max(0,v)$, holographic mode ranks by $v$, hierarchical by $b/(1+0.1d_{\rm relative})$, multisignal by $bQ$ and combined starts from $r=b(0.75+0.25Q)$. Three iterations use $m_{t+1}=0.8r+0.2P^\top m_t$, $m_0=r$, with uniform eligible outgoing edges and self-loops at sinks. Diffusion returns $m_3$. Combined uses $0.8r+0.2m_3$ and positive overlap. Ties use ascending ID. Linear candidate scans guarantee deterministic selection, with work proportional to dimensions times nodes plus path checks and edges. Exact markers are an easy lexical task. Collisions remain possible. Cube Move selects by cosine threshold and optionally expands one hop within budget.

**Optional research APIs.** For unit-modulus spectrum $K$ with conjugate symmetry, binding is $y=F^{-1}(K\odot Fx)$. Multiplication by $\overline K$ recovers $x$ because $K\overline K=1$. Frequencies 0 and 128 stay fixed. The inverse divides by 256. Test finite f64 vectors, zero, empty keys and maximum absolute round-trip error below $10^{-12}$ for normalized examples. Superposed signals may interfere.

Independent Gaussian evidence $(x,w)$ updates mean and variance $(\mu,v)$ to $\mu'=\mu+v(x-\mu)/(v+w)$ and $v'=vw/(v+w)$. Immutable or zero-variance priors stay fixed. Evidence variance must be positive. Correlated sessions violate independence. The optional annealer accepts an energy increase $\Delta$ with probability $\exp(-\Delta/T)$, multiplying $T$ by 0.985 to a floor of $10^{-8}$. No optimum is guaranteed. Explicit negation detects only equal ordered terms with opposite negation parity.

See [Axioma's rules, arithmetic and matrix derivations](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/MATHEMATICS.md) and the [implementation coverage](https://github.com/Ping-iop/Axion_Protocol/blob/master/docs/audit/0.4.0/consolidated_review_report.md).
