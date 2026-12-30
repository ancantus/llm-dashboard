//! Catalogs of llama.cpp server parameters and environment variables.
//!
//! Generated from llama.cpp's server documentation help tables. The dashboard
//! manages the alias, host, port, and model flags itself, so those are
//! excluded. Adjust kinds by hand when llama.cpp changes.

use crate::storage::presets::{CliParam, EnvironmentVariable, PresetInput};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamKind {
    NoValue,
    Integer,
    Float,
    Text,
    Choice(&'static [&'static str]),
}

pub struct ParamSpec {
    pub flag: &'static str,
    pub kind: ParamKind,
    pub description: &'static str,
}

pub const CLI_PARAMS: &[ParamSpec] = &[
    ParamSpec {
        flag: "-C",
        kind: ParamKind::Text,
        description: "CPU affinity mask: arbitrarily long hex. Complements cpu-range (default: \"\")",
    },
    ParamSpec {
        flag: "-Cb",
        kind: ParamKind::Text,
        description: "CPU affinity mask: arbitrarily long hex. Complements cpu-range-batch (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "-Cbd",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "-Cd",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "-Cr",
        kind: ParamKind::Text,
        description: "range of CPUs for affinity. Complements --cpu-mask",
    },
    ParamSpec {
        flag: "-Crb",
        kind: ParamKind::Text,
        description: "ranges of CPUs for affinity. Complements --cpu-mask-batch",
    },
    ParamSpec {
        flag: "-Crd",
        kind: ParamKind::Text,
        description: "Ranges of CPUs for affinity. Complements --cpu-mask-draft",
    },
    ParamSpec {
        flag: "--act-type",
        kind: ParamKind::Text,
        description: "activation data type, bf16 is used only where the model and the devices support it, else f32 allowed values:",
    },
    ParamSpec {
        flag: "--adaptive-decay",
        kind: ParamKind::Integer,
        description: "adaptive-p: decay rate for target adaptation over time. lower values are more reactive, higher values are",
    },
    ParamSpec {
        flag: "--adaptive-target",
        kind: ParamKind::Integer,
        description: "adaptive-p: select tokens near this probability (valid range 0.0 to 1.0; negative = disabled) (default:",
    },
    ParamSpec {
        flag: "-ag",
        kind: ParamKind::NoValue,
        description: "whether to enable CORS proxy and all built-in tools - do not enable in untrusted environments (default:",
    },
    ParamSpec {
        flag: "--agent",
        kind: ParamKind::NoValue,
        description: "whether to enable CORS proxy and all built-in tools - do not enable in untrusted environments (default:",
    },
    ParamSpec {
        flag: "--allow-unauthenticated-tools",
        kind: ParamKind::NoValue,
        description: "allow server tools, MCP servers or MCP proxy on a non-loopback address without an API key - only for trusted",
    },
    ParamSpec {
        flag: "--api-key",
        kind: ParamKind::Text,
        description: "API key to use for authentication, multiple keys can be provided as a comma-separated list (default: none)",
    },
    ParamSpec {
        flag: "--api-key-file",
        kind: ParamKind::Text,
        description: "path to file containing API keys, one per line; lines starting with a hash are treated as comments (default:",
    },
    ParamSpec {
        flag: "--api-prefix",
        kind: ParamKind::Text,
        description: "prefix path the server serves from, without the trailing slash (default: )",
    },
    ParamSpec {
        flag: "-b",
        kind: ParamKind::Integer,
        description: "logical maximum batch size (default: 2048)",
    },
    ParamSpec {
        flag: "--backend-sampling",
        kind: ParamKind::NoValue,
        description: "enable backend sampling (experimental) (default: disabled)",
    },
    ParamSpec {
        flag: "--batch-size",
        kind: ParamKind::Integer,
        description: "logical maximum batch size (default: 2048)",
    },
    ParamSpec {
        flag: "-bs",
        kind: ParamKind::NoValue,
        description: "enable backend sampling (experimental) (default: disabled)",
    },
    ParamSpec {
        flag: "-c",
        kind: ParamKind::Integer,
        description: "size of the prompt context (default: 0, 0 = loaded from model)",
    },
    ParamSpec {
        flag: "--cache-disk",
        kind: ParamKind::Text,
        description: "experimental: directory of the disk prompt cache: the prompts that are dropped from the RAM cache are saved",
    },
    ParamSpec {
        flag: "--cache-disk-max-size",
        kind: ParamKind::Integer,
        description: "set the maximum size of the disk prompt cache directory in MiB, the oldest files are removed first (default:",
    },
    ParamSpec {
        flag: "--cache-disk-min-tokens",
        kind: ParamKind::Integer,
        description: "minimum number of tokens for a prompt to be saved to the disk prompt cache, and to gain when one is loaded,",
    },
    ParamSpec {
        flag: "--cache-idle-slots",
        kind: ParamKind::NoValue,
        description: "save idle slots to the prompt cache on new task, and clear them when using unified KV (default: enabled,",
    },
    ParamSpec {
        flag: "--cache-list",
        kind: ParamKind::NoValue,
        description: "show list of models in cache",
    },
    ParamSpec {
        flag: "--cache-prompt",
        kind: ParamKind::NoValue,
        description: "whether to enable prompt caching (default: enabled)",
    },
    ParamSpec {
        flag: "--cache-ram",
        kind: ParamKind::Integer,
        description: "set the maximum cache size in MiB (default: 8192, 0 for decision models, -1 - no limit, 0 - disable)[(more",
    },
    ParamSpec {
        flag: "--cache-reuse",
        kind: ParamKind::Integer,
        description: "min chunk size to attempt reusing from the cache via KV shifting, requires prompt caching to be enabled",
    },
    ParamSpec {
        flag: "--cache-type-k",
        kind: ParamKind::Choice(&[
            "f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1", "iq4_nl", "q5_0", "q5_1",
        ]),
        description: "KV cache data type for K allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1, iq4_nl, q5_0, q5_1",
    },
    ParamSpec {
        flag: "--cache-type-k-draft",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for K for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "--cache-type-v",
        kind: ParamKind::Choice(&[
            "f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1", "iq4_nl", "q5_0", "q5_1",
        ]),
        description: "KV cache data type for V allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1, iq4_nl, q5_0, q5_1",
    },
    ParamSpec {
        flag: "--cache-type-v-draft",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for V for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "-cb",
        kind: ParamKind::NoValue,
        description: "whether to enable continuous batching (a.k.a dynamic batching) (default: enabled)",
    },
    ParamSpec {
        flag: "-cdisk",
        kind: ParamKind::Text,
        description: "experimental: directory of the disk prompt cache: the prompts that are dropped from the RAM cache are saved",
    },
    ParamSpec {
        flag: "--chat-input-special",
        kind: ParamKind::NoValue,
        description: "experimental: whether to parse special tokens from user input messages in chat completions, does not affect",
    },
    ParamSpec {
        flag: "--chat-template",
        kind: ParamKind::Text,
        description: "set custom jinja chat template (default: template taken from model's metadata) if suffix/prefix are",
    },
    ParamSpec {
        flag: "--chat-template-file",
        kind: ParamKind::Text,
        description: "set custom jinja chat template file (default: template taken from model's metadata) if suffix/prefix are",
    },
    ParamSpec {
        flag: "--chat-template-kwargs",
        kind: ParamKind::Text,
        description: "sets additional params for the json template parser, must be a valid json object string, e.g.",
    },
    ParamSpec {
        flag: "--check-tensors",
        kind: ParamKind::NoValue,
        description: "check model tensor data for invalid values (default: false)",
    },
    ParamSpec {
        flag: "--checkpoint-min-step",
        kind: ParamKind::Integer,
        description: "minimum spacing between context checkpoints in tokens (default: 8192, 0 = no minimum)",
    },
    ParamSpec {
        flag: "-cl",
        kind: ParamKind::NoValue,
        description: "show list of models in cache",
    },
    ParamSpec {
        flag: "-cmoe",
        kind: ParamKind::NoValue,
        description: "keep all Mixture of Experts (MoE) weights in the CPU",
    },
    ParamSpec {
        flag: "-cmoed",
        kind: ParamKind::NoValue,
        description: "keep all Mixture of Experts (MoE) weights in the CPU for the draft model",
    },
    ParamSpec {
        flag: "-cms",
        kind: ParamKind::Integer,
        description: "minimum spacing between context checkpoints in tokens (default: 8192, 0 = no minimum)",
    },
    ParamSpec {
        flag: "--connect",
        kind: ParamKind::NoValue,
        description: "(experimental) open a peer-to-peer tunnel for server using llama-connect (default: disabled)",
    },
    ParamSpec {
        flag: "--connect-code",
        kind: ParamKind::Text,
        description: "manually specify a 40-character code for --connect (default: generate a new one for each run)",
    },
    ParamSpec {
        flag: "--cont-batching",
        kind: ParamKind::NoValue,
        description: "whether to enable continuous batching (a.k.a dynamic batching) (default: enabled)",
    },
    ParamSpec {
        flag: "--context-shift",
        kind: ParamKind::NoValue,
        description: "whether to use context shift on infinite text generation (default: disabled)",
    },
    ParamSpec {
        flag: "--control-vector",
        kind: ParamKind::Text,
        description: "add a control vector note: use comma-separated values to add multiple control vectors",
    },
    ParamSpec {
        flag: "--control-vector-layer-range",
        kind: ParamKind::Text,
        description: "layer range to apply the control vector(s) to, start and end inclusive",
    },
    ParamSpec {
        flag: "--control-vector-scaled",
        kind: ParamKind::Text,
        description: "add a control vector with user defined scaling SCALE note: use comma-separated values (format:",
    },
    ParamSpec {
        flag: "--cors-credentials",
        kind: ParamKind::NoValue,
        description: "whether to allow credentials for CORS (default: enabled) note: if this is enabled and --cors-origins is set",
    },
    ParamSpec {
        flag: "--cors-headers",
        kind: ParamKind::Text,
        description: "comma-separated list of allowed headers for CORS (default: *)",
    },
    ParamSpec {
        flag: "--cors-methods",
        kind: ParamKind::Text,
        description: "comma-separated list of allowed methods for CORS (default: GET, POST, DELETE, OPTIONS)",
    },
    ParamSpec {
        flag: "--cors-origins",
        kind: ParamKind::Text,
        description: "comma-separated list of allowed origins for CORS (default: *) if set to special value 'localhost', only allow",
    },
    ParamSpec {
        flag: "--cpu-mask",
        kind: ParamKind::Text,
        description: "CPU affinity mask: arbitrarily long hex. Complements cpu-range (default: \"\")",
    },
    ParamSpec {
        flag: "--cpu-mask-batch",
        kind: ParamKind::Text,
        description: "CPU affinity mask: arbitrarily long hex. Complements cpu-range-batch (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "--cpu-mask-batch-draft",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "--cpu-mask-draft",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "--cpu-moe",
        kind: ParamKind::NoValue,
        description: "keep all Mixture of Experts (MoE) weights in the CPU",
    },
    ParamSpec {
        flag: "--cpu-moe-draft",
        kind: ParamKind::NoValue,
        description: "keep all Mixture of Experts (MoE) weights in the CPU for the draft model",
    },
    ParamSpec {
        flag: "--cpu-range",
        kind: ParamKind::Text,
        description: "range of CPUs for affinity. Complements --cpu-mask",
    },
    ParamSpec {
        flag: "--cpu-range-batch",
        kind: ParamKind::Text,
        description: "ranges of CPUs for affinity. Complements --cpu-mask-batch",
    },
    ParamSpec {
        flag: "--cpu-range-draft",
        kind: ParamKind::Text,
        description: "Ranges of CPUs for affinity. Complements --cpu-mask-draft",
    },
    ParamSpec {
        flag: "--cpu-strict",
        kind: ParamKind::Text,
        description: "use strict CPU placement (default: 0)",
    },
    ParamSpec {
        flag: "--cpu-strict-batch",
        kind: ParamKind::Text,
        description: "use strict CPU placement (default: same as --cpu-strict)",
    },
    ParamSpec {
        flag: "--cpu-strict-batch-draft",
        kind: ParamKind::Text,
        description: "Use strict CPU placement for draft model (default: --cpu-strict-draft)",
    },
    ParamSpec {
        flag: "--cpu-strict-draft",
        kind: ParamKind::Text,
        description: "Use strict CPU placement for draft model (default: same as --cpu-strict)",
    },
    ParamSpec {
        flag: "-cram",
        kind: ParamKind::Integer,
        description: "set the maximum cache size in MiB (default: 8192, 0 for decision models, -1 - no limit, 0 - disable)[(more",
    },
    ParamSpec {
        flag: "-ctk",
        kind: ParamKind::Choice(&[
            "f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1", "iq4_nl", "q5_0", "q5_1",
        ]),
        description: "KV cache data type for K allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1, iq4_nl, q5_0, q5_1",
    },
    ParamSpec {
        flag: "-ctkd",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for K for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "-ctv",
        kind: ParamKind::Choice(&[
            "f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1", "iq4_nl", "q5_0", "q5_1",
        ]),
        description: "KV cache data type for V allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1, iq4_nl, q5_0, q5_1",
    },
    ParamSpec {
        flag: "-ctvd",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for V for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "--ctx-checkpoints",
        kind: ParamKind::Integer,
        description: "max number of context checkpoints to create per slot (default: 32)[(more",
    },
    ParamSpec {
        flag: "--ctx-size",
        kind: ParamKind::Integer,
        description: "size of the prompt context (default: 0, 0 = loaded from model)",
    },
    ParamSpec {
        flag: "-ctxcp",
        kind: ParamKind::Integer,
        description: "max number of context checkpoints to create per slot (default: 32)[(more",
    },
    ParamSpec {
        flag: "-dev",
        kind: ParamKind::Text,
        description: "comma-separated list of devices to use for offloading (none = don't offload) use --list-devices to see a list",
    },
    ParamSpec {
        flag: "-devd",
        kind: ParamKind::Text,
        description: "comma-separated list of devices to use for offloading the draft model (none = don't offload, default: follows",
    },
    ParamSpec {
        flag: "--device",
        kind: ParamKind::Text,
        description: "comma-separated list of devices to use for offloading (none = don't offload) use --list-devices to see a list",
    },
    ParamSpec {
        flag: "--device-draft",
        kind: ParamKind::Text,
        description: "comma-separated list of devices to use for offloading the draft model (none = don't offload, default: follows",
    },
    ParamSpec {
        flag: "--docker-repo",
        kind: ParamKind::Choice(&["<repo>/"]),
        description: "Docker Hub model repository. repo is optional, default to ai/. quant is optional, default to :latest.",
    },
    ParamSpec {
        flag: "-dr",
        kind: ParamKind::Choice(&["<repo>/"]),
        description: "Docker Hub model repository. repo is optional, default to ai/. quant is optional, default to :latest.",
    },
    ParamSpec {
        flag: "--draft",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use --spec-draft-n-max or --spec-ngram-mod-n-max",
    },
    ParamSpec {
        flag: "--draft-max",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use --spec-draft-n-max or --spec-ngram-mod-n-max",
    },
    ParamSpec {
        flag: "--draft-min",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use --spec-draft-n-min or --spec-ngram-mod-n-min",
    },
    ParamSpec {
        flag: "--draft-n",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use --spec-draft-n-max or --spec-ngram-mod-n-max",
    },
    ParamSpec {
        flag: "--draft-n-min",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use --spec-draft-n-min or --spec-ngram-mod-n-min",
    },
    ParamSpec {
        flag: "--draft-p-min",
        kind: ParamKind::Text,
        description: "minimum speculative decoding probability (greedy) (default: 0.00)",
    },
    ParamSpec {
        flag: "--draft-p-split",
        kind: ParamKind::Text,
        description: "speculative decoding split probability (default: 0.10)",
    },
    ParamSpec {
        flag: "--dry-allowed-length",
        kind: ParamKind::Integer,
        description: "set allowed length for DRY sampling (default: 2)",
    },
    ParamSpec {
        flag: "--dry-base",
        kind: ParamKind::Float,
        description: "set DRY sampling base value (default: 1.75)",
    },
    ParamSpec {
        flag: "--dry-multiplier",
        kind: ParamKind::Float,
        description: "set DRY sampling multiplier (default: 0.00, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "--dry-penalty-last-n",
        kind: ParamKind::Integer,
        description: "set DRY penalty for the last n tokens (default: 64, 0 = disable)",
    },
    ParamSpec {
        flag: "--dry-sequence-breaker",
        kind: ParamKind::Text,
        description: "add sequence breaker for DRY sampling, clearing out default breakers ('\\n', ':', '\"', '*') in the process;",
    },
    ParamSpec {
        flag: "--dynatemp-exp",
        kind: ParamKind::Float,
        description: "dynamic temperature exponent (default: 1.00)",
    },
    ParamSpec {
        flag: "--dynatemp-range",
        kind: ParamKind::Float,
        description: "dynamic temperature range (default: 0.00, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "-e",
        kind: ParamKind::NoValue,
        description: "whether to process escapes sequences (\\n, \\r, \\t, \\', \\\", \\\\) (default: true)",
    },
    ParamSpec {
        flag: "--embd-gemma-default",
        kind: ParamKind::NoValue,
        description: "use default EmbeddingGemma model (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--embd-normalize",
        kind: ParamKind::Integer,
        description: "normalisation for embeddings (default: 2) (-1=none, 0=max absolute int16, 1=taxicab, 2=euclidean, >2=p-norm)",
    },
    ParamSpec {
        flag: "--embedding",
        kind: ParamKind::NoValue,
        description: "restrict to only support embedding use case; use only with dedicated embedding models (default: disabled)",
    },
    ParamSpec {
        flag: "--embeddings",
        kind: ParamKind::NoValue,
        description: "restrict to only support embedding use case; use only with dedicated embedding models (default: disabled)",
    },
    ParamSpec {
        flag: "--escape",
        kind: ParamKind::NoValue,
        description: "whether to process escapes sequences (\\n, \\r, \\t, \\', \\\", \\\\) (default: true)",
    },
    ParamSpec {
        flag: "-fa",
        kind: ParamKind::Text,
        description: "set Flash Attention use ('on', 'off', or 'auto', default: 'auto')",
    },
    ParamSpec {
        flag: "--fim-qwen-1.5b-default",
        kind: ParamKind::NoValue,
        description: "use default Qwen 2.5 Coder 1.5B (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fim-qwen-14b-spec",
        kind: ParamKind::NoValue,
        description: "use Qwen 2.5 Coder 14B + 0.5B draft for speculative decoding (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fim-qwen-30b-default",
        kind: ParamKind::NoValue,
        description: "use default Qwen 3 Coder 30B A3B Instruct (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fim-qwen-3b-default",
        kind: ParamKind::NoValue,
        description: "use default Qwen 2.5 Coder 3B (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fim-qwen-7b-default",
        kind: ParamKind::NoValue,
        description: "use default Qwen 2.5 Coder 7B (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fim-qwen-7b-spec",
        kind: ParamKind::NoValue,
        description: "use Qwen 2.5 Coder 7B + 0.5B draft for speculative decoding (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--fit",
        kind: ParamKind::Choice(&["on", "off"]),
        description: "whether to adjust unset arguments to fit in device memory ('on' or 'off', default: 'on')",
    },
    ParamSpec {
        flag: "-fit",
        kind: ParamKind::Choice(&["on", "off"]),
        description: "whether to adjust unset arguments to fit in device memory ('on' or 'off', default: 'on')",
    },
    ParamSpec {
        flag: "--fit-ctx",
        kind: ParamKind::Integer,
        description: "minimum ctx size that can be set by --fit option, default: 4096",
    },
    ParamSpec {
        flag: "--fit-target",
        kind: ParamKind::Text,
        description: "target margin per device for --fit, comma-separated list of values, single value is broadcast across all",
    },
    ParamSpec {
        flag: "-fitc",
        kind: ParamKind::Integer,
        description: "minimum ctx size that can be set by --fit option, default: 4096",
    },
    ParamSpec {
        flag: "-fitt",
        kind: ParamKind::Text,
        description: "target margin per device for --fit, comma-separated list of values, single value is broadcast across all",
    },
    ParamSpec {
        flag: "--flash-attn",
        kind: ParamKind::Text,
        description: "set Flash Attention use ('on', 'off', or 'auto', default: 'auto')",
    },
    ParamSpec {
        flag: "--frequency-penalty",
        kind: ParamKind::Float,
        description: "repeat alpha frequency penalty (default: 0.00, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "--gpt-oss-120b-default",
        kind: ParamKind::NoValue,
        description: "use gpt-oss-120b (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--gpt-oss-20b-default",
        kind: ParamKind::NoValue,
        description: "use gpt-oss-20b (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--gpu-layers",
        kind: ParamKind::Text,
        description: "max. number of layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "--gpu-layers-draft",
        kind: ParamKind::Integer,
        description: "max. number of draft model layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "--grammar",
        kind: ParamKind::Text,
        description: "BNF-like grammar to constrain generations (see samples in grammars/ dir)",
    },
    ParamSpec {
        flag: "--grammar-file",
        kind: ParamKind::Text,
        description: "file to read grammar from",
    },
    ParamSpec {
        flag: "--hf-repo-draft",
        kind: ParamKind::Choice(&[":quant"]),
        description: "Same as --hf-repo, but for the draft model (default: unused)",
    },
    ParamSpec {
        flag: "-hfd",
        kind: ParamKind::Choice(&[":quant"]),
        description: "Same as --hf-repo, but for the draft model (default: unused)",
    },
    ParamSpec {
        flag: "-hff",
        kind: ParamKind::Text,
        description: "Hugging Face model file. If specified, it will override the quant in --hf-repo (default: unused)",
    },
    ParamSpec {
        flag: "-hfr",
        kind: ParamKind::Choice(&[":quant"]),
        description: "Hugging Face model repository; quant is optional, case-insensitive, default to Q4_K_M, or falls back to the",
    },
    ParamSpec {
        flag: "-hfrd",
        kind: ParamKind::Choice(&[":quant"]),
        description: "Same as --hf-repo, but for the draft model (default: unused)",
    },
    ParamSpec {
        flag: "-hft",
        kind: ParamKind::Text,
        description: "Hugging Face access token (default: value from HF_TOKEN environment variable)",
    },
    ParamSpec {
        flag: "--ignore-eos",
        kind: ParamKind::NoValue,
        description: "ignore end of stream token and continue generating (implies --logit-bias EOS-inf)",
    },
    ParamSpec {
        flag: "--image-max-tokens",
        kind: ParamKind::Integer,
        description: "maximum number of tokens each image can take, only used by vision models with dynamic resolution (default:",
    },
    ParamSpec {
        flag: "--image-min-tokens",
        kind: ParamKind::Integer,
        description: "minimum number of tokens each image can take, only used by vision models with dynamic resolution (default:",
    },
    ParamSpec {
        flag: "-j",
        kind: ParamKind::Text,
        description: "JSON schema to constrain generations (https://json-schema.org/), e.g. {\"type\": \"object\"} for any JSON object",
    },
    ParamSpec {
        flag: "-jf",
        kind: ParamKind::Text,
        description: "File containing a JSON schema to constrain generations (https://json-schema.org/), e.g. {\"type\": \"object\"}",
    },
    ParamSpec {
        flag: "--jinja",
        kind: ParamKind::NoValue,
        description: "whether to use jinja template engine for chat (default: enabled)",
    },
    ParamSpec {
        flag: "--json-schema",
        kind: ParamKind::Text,
        description: "JSON schema to constrain generations (https://json-schema.org/), e.g. {\"type\": \"object\"} for any JSON object",
    },
    ParamSpec {
        flag: "--json-schema-file",
        kind: ParamKind::Text,
        description: "File containing a JSON schema to constrain generations (https://json-schema.org/), e.g. {\"type\": \"object\"}",
    },
    ParamSpec {
        flag: "--keep",
        kind: ParamKind::Integer,
        description: "number of tokens to keep from the initial prompt (default: 0, -1 = all)",
    },
    ParamSpec {
        flag: "--kv-offload",
        kind: ParamKind::NoValue,
        description: "whether to enable KV cache offloading (default: enabled)",
    },
    ParamSpec {
        flag: "--kv-unified",
        kind: ParamKind::NoValue,
        description: "use single unified KV buffer shared across all sequences (default: enabled if number of slots is auto)",
    },
    ParamSpec {
        flag: "--kv-unified-per-slot",
        kind: ParamKind::Integer,
        description: "context limit per parallel slot (default: unset, behavior unchanged). when set without -c/--ctx-size, the",
    },
    ParamSpec {
        flag: "--kv-unified-preempt",
        kind: ParamKind::NoValue,
        description: "when the unified KV cache is full, pause the newest request and recompute it later instead of failing",
    },
    ParamSpec {
        flag: "-kvo",
        kind: ParamKind::NoValue,
        description: "whether to enable KV cache offloading (default: enabled)",
    },
    ParamSpec {
        flag: "-kvu",
        kind: ParamKind::NoValue,
        description: "use single unified KV buffer shared across all sequences (default: enabled if number of slots is auto)",
    },
    ParamSpec {
        flag: "-l",
        kind: ParamKind::Text,
        description: "modifies the likelihood of token appearing in the completion, i.e. --logit-bias 15043+1 to increase",
    },
    ParamSpec {
        flag: "--lazy-mode",
        kind: ParamKind::Text,
        description: "on-demand reading of certain tensors, for example per-layer embeddings (default: auto) - on: read the rows of",
    },
    ParamSpec {
        flag: "-lcd",
        kind: ParamKind::Text,
        description: "path to dynamic lookup cache to use for lookup decoding (updated by generation)",
    },
    ParamSpec {
        flag: "-lcs",
        kind: ParamKind::Text,
        description: "path to static lookup cache to use for lookup decoding (not updated by generation)",
    },
    ParamSpec {
        flag: "--list-devices",
        kind: ParamKind::NoValue,
        description: "print list of available devices and exit",
    },
    ParamSpec {
        flag: "-lm",
        kind: ParamKind::Text,
        description: "model loading mode (default: auto) - auto: mmap, unless a device does not support it - none: no special",
    },
    ParamSpec {
        flag: "--load-mode",
        kind: ParamKind::Text,
        description: "model loading mode (default: auto) - auto: mmap, unless a device does not support it - none: no special",
    },
    ParamSpec {
        flag: "--log-colors",
        kind: ParamKind::Choice(&["on", "off", "auto"]),
        description: "Set colored logging ('on', 'off', or 'auto', default: 'auto') 'auto' enables colors when output is to a",
    },
    ParamSpec {
        flag: "--log-disable",
        kind: ParamKind::NoValue,
        description: "Log disable",
    },
    ParamSpec {
        flag: "--log-file",
        kind: ParamKind::Text,
        description: "Log to file",
    },
    ParamSpec {
        flag: "--log-jsonl",
        kind: ParamKind::NoValue,
        description: "Log as JSONL (one JSON object per line) to stdout, this also disables colored logging (default: disabled)",
    },
    ParamSpec {
        flag: "--log-prefix",
        kind: ParamKind::NoValue,
        description: "Enable prefix in log messages",
    },
    ParamSpec {
        flag: "--log-prompts-dir",
        kind: ParamKind::Text,
        description: "Log prompts to directory (auto-created if not present; only used for debugging, default: disabled)",
    },
    ParamSpec {
        flag: "--log-timestamps",
        kind: ParamKind::NoValue,
        description: "Enable timestamps in log messages",
    },
    ParamSpec {
        flag: "--log-verbose",
        kind: ParamKind::NoValue,
        description: "Set verbosity level to infinity (i.e. log all messages, useful for debugging)",
    },
    ParamSpec {
        flag: "--log-verbosity",
        kind: ParamKind::Integer,
        description: "Set the verbosity threshold. Messages with a higher verbosity will be ignored. Values: - 0: generic output -",
    },
    ParamSpec {
        flag: "--logit-bias",
        kind: ParamKind::Text,
        description: "modifies the likelihood of token appearing in the completion, i.e. --logit-bias 15043+1 to increase",
    },
    ParamSpec {
        flag: "--lookup-cache-dynamic",
        kind: ParamKind::Text,
        description: "path to dynamic lookup cache to use for lookup decoding (updated by generation)",
    },
    ParamSpec {
        flag: "--lookup-cache-static",
        kind: ParamKind::Text,
        description: "path to static lookup cache to use for lookup decoding (not updated by generation)",
    },
    ParamSpec {
        flag: "--lora",
        kind: ParamKind::Text,
        description: "path to LoRA adapter (use comma-separated values to load multiple adapters)",
    },
    ParamSpec {
        flag: "--lora-init-without-apply",
        kind: ParamKind::NoValue,
        description: "load LoRA adapters without applying them (apply later via POST /lora-adapters) (default: disabled)",
    },
    ParamSpec {
        flag: "--lora-scaled",
        kind: ParamKind::Text,
        description: "path to LoRA adapter with user defined scaling (format: FNAME:SCALE,...) note: use comma-separated values",
    },
    ParamSpec {
        flag: "-lv",
        kind: ParamKind::Integer,
        description: "Set the verbosity threshold. Messages with a higher verbosity will be ignored. Values: - 0: generic output -",
    },
    ParamSpec {
        flag: "-lzm",
        kind: ParamKind::Text,
        description: "on-demand reading of certain tensors, for example per-layer embeddings (default: auto) - on: read the rows of",
    },
    ParamSpec {
        flag: "--main-gpu",
        kind: ParamKind::Text,
        description: "the GPU to use for the model (with split-mode = none), or for intermediate results and KV (with split-mode =",
    },
    ParamSpec {
        flag: "--mcp-servers-config",
        kind: ParamKind::Text,
        description: "experimental: path to JSON file with MCP server definitions (Cursor-compatible format) - do not enable in",
    },
    ParamSpec {
        flag: "--mcp-servers-json",
        kind: ParamKind::Text,
        description: "experimental: inline JSON with MCP server definitions (Cursor-compatible format) - do not enable in untrusted",
    },
    ParamSpec {
        flag: "-md",
        kind: ParamKind::Text,
        description: "draft model for speculative decoding (default: unused)",
    },
    ParamSpec {
        flag: "--media-allow-private-urls",
        kind: ParamKind::NoValue,
        description: "allow http(s) media URLs (e.g. image_url) that point to local or private addresses (default: disabled, only",
    },
    ParamSpec {
        flag: "--media-path",
        kind: ParamKind::Text,
        description: "directory for loading local media files; files can be accessed via file:// URLs using relative paths",
    },
    ParamSpec {
        flag: "--metrics",
        kind: ParamKind::NoValue,
        description: "enable prometheus compatible metrics endpoint (default: disabled)",
    },
    ParamSpec {
        flag: "-mg",
        kind: ParamKind::Text,
        description: "the GPU to use for the model (with split-mode = none), or for intermediate results and KV (with split-mode =",
    },
    ParamSpec {
        flag: "--min-p",
        kind: ParamKind::Float,
        description: "min-p sampling (default: 0.05, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "--mirostat",
        kind: ParamKind::Integer,
        description: "use Mirostat sampling. Top K, Nucleus and Locally Typical samplers are ignored if used. (default: 0, 0 =",
    },
    ParamSpec {
        flag: "--mirostat-ent",
        kind: ParamKind::Float,
        description: "Mirostat target entropy, parameter tau (default: 5.00)",
    },
    ParamSpec {
        flag: "--mirostat-lr",
        kind: ParamKind::Float,
        description: "Mirostat learning rate, parameter eta (default: 0.10)",
    },
    ParamSpec {
        flag: "-mm",
        kind: ParamKind::Text,
        description: "path to a multimodal projector file. see tools/mtmd/README.md note: if -hf is used, this argument can be",
    },
    ParamSpec {
        flag: "-mmdev",
        kind: ParamKind::Text,
        description: "device to use for multimodal projector (none = don't offload, default: follows --device) use --list-devices",
    },
    ParamSpec {
        flag: "--mmproj",
        kind: ParamKind::Text,
        description: "path to a multimodal projector file. see tools/mtmd/README.md note: if -hf is used, this argument can be",
    },
    ParamSpec {
        flag: "--mmproj-auto",
        kind: ParamKind::NoValue,
        description: "whether to use multimodal projector file (if available), useful when using -hf (default: enabled)",
    },
    ParamSpec {
        flag: "--mmproj-device",
        kind: ParamKind::Text,
        description: "device to use for multimodal projector (none = don't offload, default: follows --device) use --list-devices",
    },
    ParamSpec {
        flag: "--mmproj-offload",
        kind: ParamKind::NoValue,
        description: "whether to enable GPU offloading for multimodal projector (default: enabled)",
    },
    ParamSpec {
        flag: "--mmproj-url",
        kind: ParamKind::Text,
        description: "URL to a multimodal projector file. see tools/mtmd/README.md",
    },
    ParamSpec {
        flag: "-mmu",
        kind: ParamKind::Text,
        description: "URL to a multimodal projector file. see tools/mtmd/README.md",
    },
    ParamSpec {
        flag: "--model-draft",
        kind: ParamKind::Text,
        description: "draft model for speculative decoding (default: unused)",
    },
    ParamSpec {
        flag: "--model-url",
        kind: ParamKind::Text,
        description: "model download url (default: unused)",
    },
    ParamSpec {
        flag: "--models-autoload",
        kind: ParamKind::NoValue,
        description: "for router server, whether to automatically load models (default: enabled)",
    },
    ParamSpec {
        flag: "--models-dir",
        kind: ParamKind::Text,
        description: "directory containing models for the router server (default: disabled)",
    },
    ParamSpec {
        flag: "--models-max",
        kind: ParamKind::Integer,
        description: "for router server, maximum number of models to load simultaneously (default: 4, 0 = unlimited)",
    },
    ParamSpec {
        flag: "--models-memory-margin",
        kind: ParamKind::Integer,
        description: "for router server, MiB of device memory to keep free per device, unload LRU models until a new one fits",
    },
    ParamSpec {
        flag: "--models-preset",
        kind: ParamKind::Text,
        description: "path to INI file containing model presets for the router server (default: disabled)",
    },
    ParamSpec {
        flag: "--moe-cache-cpu-share",
        kind: ParamKind::Text,
        description: "share of the MoE cache misses that the CPU computes from the host experts instead of uploading them to the",
    },
    ParamSpec {
        flag: "--moe-cache-fit",
        kind: ParamKind::NoValue,
        description: "pick the MoE cache arguments that are not given from the free memory and the CPUs: the experts kept in the",
    },
    ParamSpec {
        flag: "--moe-cache-mib",
        kind: ParamKind::Integer,
        description: "GPU cache size in MiB for the MoE experts kept in the CPU. with multiple GPUs, it is split among them like",
    },
    ParamSpec {
        flag: "--mtmd-batch-max-tokens",
        kind: ParamKind::Integer,
        description: "maximum number of image tokens per batch when encoding images (default: 1024)",
    },
    ParamSpec {
        flag: "-mu",
        kind: ParamKind::Text,
        description: "model download url (default: unused)",
    },
    ParamSpec {
        flag: "-n",
        kind: ParamKind::Integer,
        description: "number of tokens to predict (default: -1, -1 = infinity)",
    },
    ParamSpec {
        flag: "--n-cpu-ffn",
        kind: ParamKind::Integer,
        description: "keep the dense FFN weights of the first N layers in the CPU (dense models; for MoE expert weights use",
    },
    ParamSpec {
        flag: "--n-cpu-moe",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU",
    },
    ParamSpec {
        flag: "--n-cpu-moe-draft",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU for the draft model",
    },
    ParamSpec {
        flag: "--n-gpu-layers",
        kind: ParamKind::Text,
        description: "max. number of layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "--n-gpu-layers-draft",
        kind: ParamKind::Integer,
        description: "max. number of draft model layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "--n-predict",
        kind: ParamKind::Integer,
        description: "number of tokens to predict (default: -1, -1 = infinity)",
    },
    ParamSpec {
        flag: "-ncffn",
        kind: ParamKind::Integer,
        description: "keep the dense FFN weights of the first N layers in the CPU (dense models; for MoE expert weights use",
    },
    ParamSpec {
        flag: "-ncmoe",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU",
    },
    ParamSpec {
        flag: "-ncmoed",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU for the draft model",
    },
    ParamSpec {
        flag: "-ngl",
        kind: ParamKind::Text,
        description: "max. number of layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "-ngld",
        kind: ParamKind::Integer,
        description: "max. number of draft model layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "-nkvo",
        kind: ParamKind::NoValue,
        description: "whether to enable KV cache offloading (default: enabled)",
    },
    ParamSpec {
        flag: "-no-ag",
        kind: ParamKind::NoValue,
        description: "whether to enable CORS proxy and all built-in tools - do not enable in untrusted environments (default:",
    },
    ParamSpec {
        flag: "--no-agent",
        kind: ParamKind::NoValue,
        description: "whether to enable CORS proxy and all built-in tools - do not enable in untrusted environments (default:",
    },
    ParamSpec {
        flag: "--no-cache-idle-slots",
        kind: ParamKind::NoValue,
        description: "save idle slots to the prompt cache on new task, and clear them when using unified KV (default: enabled,",
    },
    ParamSpec {
        flag: "--no-cache-prompt",
        kind: ParamKind::NoValue,
        description: "whether to enable prompt caching (default: enabled)",
    },
    ParamSpec {
        flag: "--no-chat-input-special",
        kind: ParamKind::NoValue,
        description: "experimental: whether to parse special tokens from user input messages in chat completions, does not affect",
    },
    ParamSpec {
        flag: "--no-cont-batching",
        kind: ParamKind::NoValue,
        description: "whether to enable continuous batching (a.k.a dynamic batching) (default: enabled)",
    },
    ParamSpec {
        flag: "--no-context-shift",
        kind: ParamKind::NoValue,
        description: "whether to use context shift on infinite text generation (default: disabled)",
    },
    ParamSpec {
        flag: "--no-cors-credentials",
        kind: ParamKind::NoValue,
        description: "whether to allow credentials for CORS (default: enabled) note: if this is enabled and --cors-origins is set",
    },
    ParamSpec {
        flag: "--no-escape",
        kind: ParamKind::NoValue,
        description: "whether to process escapes sequences (\\n, \\r, \\t, \\', \\\", \\\\) (default: true)",
    },
    ParamSpec {
        flag: "--no-host",
        kind: ParamKind::NoValue,
        description: "bypass host buffer allowing extra buffers to be used",
    },
    ParamSpec {
        flag: "--no-jinja",
        kind: ParamKind::NoValue,
        description: "whether to use jinja template engine for chat (default: enabled)",
    },
    ParamSpec {
        flag: "--no-kv-offload",
        kind: ParamKind::NoValue,
        description: "whether to enable KV cache offloading (default: enabled)",
    },
    ParamSpec {
        flag: "--no-kv-unified",
        kind: ParamKind::NoValue,
        description: "use single unified KV buffer shared across all sequences (default: enabled if number of slots is auto)",
    },
    ParamSpec {
        flag: "--no-kv-unified-preempt",
        kind: ParamKind::NoValue,
        description: "when the unified KV cache is full, pause the newest request and recompute it later instead of failing",
    },
    ParamSpec {
        flag: "-no-kvu",
        kind: ParamKind::NoValue,
        description: "use single unified KV buffer shared across all sequences (default: enabled if number of slots is auto)",
    },
    ParamSpec {
        flag: "--no-log-jsonl",
        kind: ParamKind::NoValue,
        description: "Log as JSONL (one JSON object per line) to stdout, this also disables colored logging (default: disabled)",
    },
    ParamSpec {
        flag: "--no-log-prefix",
        kind: ParamKind::NoValue,
        description: "Enable prefix in log messages",
    },
    ParamSpec {
        flag: "--no-log-timestamps",
        kind: ParamKind::NoValue,
        description: "Enable timestamps in log messages",
    },
    ParamSpec {
        flag: "--no-mmproj",
        kind: ParamKind::NoValue,
        description: "whether to use multimodal projector file (if available), useful when using -hf (default: enabled)",
    },
    ParamSpec {
        flag: "--no-mmproj-auto",
        kind: ParamKind::NoValue,
        description: "whether to use multimodal projector file (if available), useful when using -hf (default: enabled)",
    },
    ParamSpec {
        flag: "--no-mmproj-offload",
        kind: ParamKind::NoValue,
        description: "whether to enable GPU offloading for multimodal projector (default: enabled)",
    },
    ParamSpec {
        flag: "--no-models-autoload",
        kind: ParamKind::NoValue,
        description: "for router server, whether to automatically load models (default: enabled)",
    },
    ParamSpec {
        flag: "--no-op-offload",
        kind: ParamKind::NoValue,
        description: "whether to offload host tensor operations to device (default: true)",
    },
    ParamSpec {
        flag: "--no-perf",
        kind: ParamKind::NoValue,
        description: "whether to enable internal libllama performance timings (default: false)",
    },
    ParamSpec {
        flag: "--no-prefill-assistant",
        kind: ParamKind::NoValue,
        description: "whether to prefill the assistant's response if the last message is an assistant message (default: prefill",
    },
    ParamSpec {
        flag: "--no-reasoning-preserve",
        kind: ParamKind::NoValue,
        description: "preserve reasoning trace in the full history, not just the last assistant message (default: enabled)",
    },
    ParamSpec {
        flag: "--no-repack",
        kind: ParamKind::NoValue,
        description: "whether to enable weight repacking (default: enabled)",
    },
    ParamSpec {
        flag: "--no-skip-chat-parsing",
        kind: ParamKind::NoValue,
        description: "force a pure content parser, even if a Jinja template is specified; model will output everything in the",
    },
    ParamSpec {
        flag: "--no-slots",
        kind: ParamKind::NoValue,
        description: "expose slots monitoring endpoint (default: enabled)",
    },
    ParamSpec {
        flag: "--no-spec-draft-backend-sampling",
        kind: ParamKind::NoValue,
        description: "offload draft sampling to the backend (default: enabled)",
    },
    ParamSpec {
        flag: "--no-ui",
        kind: ParamKind::NoValue,
        description: "whether to enable Llama Chat, the built-in chat app (default: enabled)",
    },
    ParamSpec {
        flag: "--no-ui-mcp-proxy",
        kind: ParamKind::NoValue,
        description: "experimental: whether to enable MCP CORS proxy, for Llama Chat to reach public MCP servers without CORS",
    },
    ParamSpec {
        flag: "--no-warmup",
        kind: ParamKind::NoValue,
        description: "whether to perform warmup with an empty run (default: enabled)",
    },
    ParamSpec {
        flag: "--no-webui",
        kind: ParamKind::NoValue,
        description: "whether to enable Llama Chat, the built-in chat app (default: enabled)",
    },
    ParamSpec {
        flag: "--no-webui-mcp-proxy",
        kind: ParamKind::NoValue,
        description: "experimental: whether to enable MCP CORS proxy, for Llama Chat to reach public MCP servers without CORS",
    },
    ParamSpec {
        flag: "-nocb",
        kind: ParamKind::NoValue,
        description: "whether to enable continuous batching (a.k.a dynamic batching) (default: enabled)",
    },
    ParamSpec {
        flag: "-np",
        kind: ParamKind::Integer,
        description: "number of server slots (default: -1, -1 = auto)",
    },
    ParamSpec {
        flag: "-nr",
        kind: ParamKind::NoValue,
        description: "whether to enable weight repacking (default: enabled)",
    },
    ParamSpec {
        flag: "--numa",
        kind: ParamKind::Text,
        description: "attempt optimizations that help on some NUMA systems - distribute: spread execution evenly over all nodes -",
    },
    ParamSpec {
        flag: "--offline",
        kind: ParamKind::NoValue,
        description: "Offline mode: forces use of cache, prevents network access",
    },
    ParamSpec {
        flag: "--op-offload",
        kind: ParamKind::NoValue,
        description: "whether to offload host tensor operations to device (default: true)",
    },
    ParamSpec {
        flag: "-ot",
        kind: ParamKind::Text,
        description: "override tensor buffer type",
    },
    ParamSpec {
        flag: "-otd",
        kind: ParamKind::Text,
        description: "override tensor buffer type for draft model",
    },
    ParamSpec {
        flag: "--override-kv",
        kind: ParamKind::Text,
        description: "advanced option to override model metadata by key. to specify multiple overrides, either use comma-separated",
    },
    ParamSpec {
        flag: "--override-tensor",
        kind: ParamKind::Text,
        description: "override tensor buffer type",
    },
    ParamSpec {
        flag: "--override-tensor-draft",
        kind: ParamKind::Text,
        description: "override tensor buffer type for draft model",
    },
    ParamSpec {
        flag: "--parallel",
        kind: ParamKind::Integer,
        description: "number of server slots (default: -1, -1 = auto)",
    },
    ParamSpec {
        flag: "--path",
        kind: ParamKind::Text,
        description: "path to serve static files from (default: )",
    },
    ParamSpec {
        flag: "--perf",
        kind: ParamKind::NoValue,
        description: "whether to enable internal libllama performance timings (default: false)",
    },
    ParamSpec {
        flag: "--ple",
        kind: ParamKind::Text,
        description: "extra GGUF shards for the model, comma separated; may be given more than once paths may live anywhere,",
    },
    ParamSpec {
        flag: "--poll",
        kind: ParamKind::Text,
        description: "use polling level to wait for work (0 - no polling, default: 50)",
    },
    ParamSpec {
        flag: "--poll-batch",
        kind: ParamKind::Text,
        description: "use polling to wait for work (default: same as --poll)",
    },
    ParamSpec {
        flag: "--poll-batch-draft",
        kind: ParamKind::Text,
        description: "Use polling to wait for draft model work (default: --poll-draft)",
    },
    ParamSpec {
        flag: "--poll-draft",
        kind: ParamKind::Text,
        description: "Use polling to wait for draft model work (default: same as --poll)",
    },
    ParamSpec {
        flag: "--pooling",
        kind: ParamKind::Text,
        description: "pooling type for embeddings, use model default if unspecified",
    },
    ParamSpec {
        flag: "--predict",
        kind: ParamKind::Integer,
        description: "number of tokens to predict (default: -1, -1 = infinity)",
    },
    ParamSpec {
        flag: "--prefill-assistant",
        kind: ParamKind::NoValue,
        description: "whether to prefill the assistant's response if the last message is an assistant message (default: prefill",
    },
    ParamSpec {
        flag: "--presence-penalty",
        kind: ParamKind::Float,
        description: "repeat alpha presence penalty (default: 0.00, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "--prio",
        kind: ParamKind::Integer,
        description: "set process/thread priority : low(-1), normal(0), medium(1), high(2), realtime(3) (default: 0)",
    },
    ParamSpec {
        flag: "--prio-batch",
        kind: ParamKind::Integer,
        description: "set process/thread priority : 0-normal, 1-medium, 2-high, 3-realtime (default: 0)",
    },
    ParamSpec {
        flag: "--prio-batch-draft",
        kind: ParamKind::Integer,
        description: "set draft process/thread priority : 0-normal, 1-medium, 2-high, 3-realtime (default: 0)",
    },
    ParamSpec {
        flag: "--prio-draft",
        kind: ParamKind::Integer,
        description: "set draft process/thread priority : 0-normal, 1-medium, 2-high, 3-realtime (default: 0)",
    },
    ParamSpec {
        flag: "--prompt-hints",
        kind: ParamKind::Choice(&["on", "off"]),
        description: "add tool-choice hints to chat prompts ('on' or 'off', default: 'on')",
    },
    ParamSpec {
        flag: "--props",
        kind: ParamKind::NoValue,
        description: "enable changing global properties via POST /props (default: disabled)",
    },
    ParamSpec {
        flag: "-r",
        kind: ParamKind::Text,
        description: "halt generation at PROMPT, return control in interactive mode",
    },
    ParamSpec {
        flag: "-rea",
        kind: ParamKind::Choice(&["on", "off", "auto"]),
        description: "Use reasoning/thinking in the chat ('on', 'off', or 'auto', default: 'auto' (detect from template))",
    },
    ParamSpec {
        flag: "--reasoning",
        kind: ParamKind::Choice(&["on", "off", "auto"]),
        description: "Use reasoning/thinking in the chat ('on', 'off', or 'auto', default: 'auto' (detect from template))",
    },
    ParamSpec {
        flag: "--reasoning-budget",
        kind: ParamKind::Integer,
        description: "token budget for thinking: -1 for unrestricted, 0 for immediate end, N>0 for token budget (default: -1)",
    },
    ParamSpec {
        flag: "--reasoning-budget-message",
        kind: ParamKind::Text,
        description: "message injected before the end-of-thinking tag when reasoning budget is exhausted (default: none)",
    },
    ParamSpec {
        flag: "--reasoning-effort",
        kind: ParamKind::Text,
        description: "reasoning effort level given to the chat template: 'default' to keep the template default, or a level such as",
    },
    ParamSpec {
        flag: "--reasoning-format",
        kind: ParamKind::Text,
        description: "controls whether thought tags are allowed and/or extracted from the response, and in which format they're",
    },
    ParamSpec {
        flag: "--reasoning-preserve",
        kind: ParamKind::NoValue,
        description: "preserve reasoning trace in the full history, not just the last assistant message (default: enabled)",
    },
    ParamSpec {
        flag: "--repack",
        kind: ParamKind::NoValue,
        description: "whether to enable weight repacking (default: enabled)",
    },
    ParamSpec {
        flag: "--repeat-last-n",
        kind: ParamKind::Integer,
        description: "last n tokens to consider for penalize (default: 64, 0 = disabled)",
    },
    ParamSpec {
        flag: "--repeat-penalty",
        kind: ParamKind::Float,
        description: "penalize repeat sequence of tokens (default: 1.00, 1.0 = disabled)",
    },
    ParamSpec {
        flag: "--rerank",
        kind: ParamKind::NoValue,
        description: "enable reranking endpoint on server (default: disabled)",
    },
    ParamSpec {
        flag: "--reranking",
        kind: ParamKind::NoValue,
        description: "enable reranking endpoint on server (default: disabled)",
    },
    ParamSpec {
        flag: "--reuse-port",
        kind: ParamKind::NoValue,
        description: "allow multiple sockets to bind to the same port (default: disabled)",
    },
    ParamSpec {
        flag: "--reverse-prompt",
        kind: ParamKind::Text,
        description: "halt generation at PROMPT, return control in interactive mode",
    },
    ParamSpec {
        flag: "--rope-freq-base",
        kind: ParamKind::Integer,
        description: "RoPE base frequency, used by NTK-aware scaling (default: loaded from model)",
    },
    ParamSpec {
        flag: "--rope-freq-scale",
        kind: ParamKind::Integer,
        description: "RoPE frequency scaling factor, expands context by a factor of 1/N",
    },
    ParamSpec {
        flag: "--rope-scale",
        kind: ParamKind::Integer,
        description: "RoPE context scaling factor, expands context by a factor of N",
    },
    ParamSpec {
        flag: "--rope-scaling",
        kind: ParamKind::Text,
        description: "RoPE frequency scaling method, defaults to linear unless specified by the model",
    },
    ParamSpec {
        flag: "--rpc",
        kind: ParamKind::Text,
        description: "comma-separated list of RPC servers (host:port)",
    },
    ParamSpec {
        flag: "-s",
        kind: ParamKind::Text,
        description: "RNG seed (default: -1, use random seed for -1)",
    },
    ParamSpec {
        flag: "--sampler-seq",
        kind: ParamKind::Text,
        description: "simplified sequence for samplers that will be used (default: edskypmxt)",
    },
    ParamSpec {
        flag: "--samplers",
        kind: ParamKind::Text,
        description: "samplers that will be used for generation in the order, separated by ';' (default:",
    },
    ParamSpec {
        flag: "--sampling-seq",
        kind: ParamKind::Text,
        description: "simplified sequence for samplers that will be used (default: edskypmxt)",
    },
    ParamSpec {
        flag: "--seed",
        kind: ParamKind::Text,
        description: "RNG seed (default: -1, use random seed for -1)",
    },
    ParamSpec {
        flag: "--service-sock",
        kind: ParamKind::Text,
        description: "for router server, UNIX socket (ending in .sock) of the service API used by 'llama service' (default:",
    },
    ParamSpec {
        flag: "--shard",
        kind: ParamKind::Text,
        description: "extra GGUF shards for the model, comma separated; may be given more than once paths may live anywhere,",
    },
    ParamSpec {
        flag: "--skip-chat-parsing",
        kind: ParamKind::NoValue,
        description: "force a pure content parser, even if a Jinja template is specified; model will output everything in the",
    },
    ParamSpec {
        flag: "--sleep-idle-seconds",
        kind: ParamKind::Text,
        description: "number of seconds of idleness after which the server will sleep (default: -1; -1 = disabled)",
    },
    ParamSpec {
        flag: "--slot-prompt-similarity",
        kind: ParamKind::Text,
        description: "how much the prompt of a request must match the prompt of a slot in order to use that slot (default: 0.10,",
    },
    ParamSpec {
        flag: "--slot-save-path",
        kind: ParamKind::Text,
        description: "path to save slot kv cache (default: disabled)",
    },
    ParamSpec {
        flag: "--slots",
        kind: ParamKind::NoValue,
        description: "expose slots monitoring endpoint (default: enabled)",
    },
    ParamSpec {
        flag: "-sm",
        kind: ParamKind::Text,
        description: "how to split the model across multiple GPUs, one of: - none: use one GPU only - layer (default): split layers",
    },
    ParamSpec {
        flag: "-sp",
        kind: ParamKind::NoValue,
        description: "special tokens output enabled (default: false)",
    },
    ParamSpec {
        flag: "--spec-default",
        kind: ParamKind::NoValue,
        description: "enable default speculative decoding config",
    },
    ParamSpec {
        flag: "--spec-draft-backend-sampling",
        kind: ParamKind::NoValue,
        description: "offload draft sampling to the backend (default: enabled)",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-mask",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-mask-batch",
        kind: ParamKind::Text,
        description: "Draft model CPU affinity mask. Complements cpu-range-draft (default: same as --cpu-mask)",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-moe",
        kind: ParamKind::NoValue,
        description: "keep all Mixture of Experts (MoE) weights in the CPU for the draft model",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-range",
        kind: ParamKind::Text,
        description: "Ranges of CPUs for affinity. Complements --cpu-mask-draft",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-strict",
        kind: ParamKind::Text,
        description: "Use strict CPU placement for draft model (default: same as --cpu-strict)",
    },
    ParamSpec {
        flag: "--spec-draft-cpu-strict-batch",
        kind: ParamKind::Text,
        description: "Use strict CPU placement for draft model (default: --cpu-strict-draft)",
    },
    ParamSpec {
        flag: "--spec-draft-device",
        kind: ParamKind::Text,
        description: "comma-separated list of devices to use for offloading the draft model (none = don't offload, default: follows",
    },
    ParamSpec {
        flag: "--spec-draft-hf",
        kind: ParamKind::Choice(&[":quant"]),
        description: "Same as --hf-repo, but for the draft model (default: unused)",
    },
    ParamSpec {
        flag: "--spec-draft-model",
        kind: ParamKind::Text,
        description: "draft model for speculative decoding (default: unused)",
    },
    ParamSpec {
        flag: "--spec-draft-n-cpu-moe",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU for the draft model",
    },
    ParamSpec {
        flag: "--spec-draft-n-max",
        kind: ParamKind::Integer,
        description: "number of tokens to draft for speculative decoding (default: 3)",
    },
    ParamSpec {
        flag: "--spec-draft-n-min",
        kind: ParamKind::Integer,
        description: "minimum number of draft tokens to use for speculative decoding (default: 0)",
    },
    ParamSpec {
        flag: "--spec-draft-n-ubatch",
        kind: ParamKind::Integer,
        description: "physical maximum batch size of the draft context, use a smaller value to spare VRAM (default: 0 - same as",
    },
    ParamSpec {
        flag: "--spec-draft-ncmoe",
        kind: ParamKind::Integer,
        description: "keep the Mixture of Experts (MoE) weights of the first N layers in the CPU for the draft model",
    },
    ParamSpec {
        flag: "--spec-draft-ngl",
        kind: ParamKind::Integer,
        description: "max. number of draft model layers to store in VRAM, either an exact number, 'auto', or 'all' (default: auto)",
    },
    ParamSpec {
        flag: "--spec-draft-override-tensor",
        kind: ParamKind::Text,
        description: "override tensor buffer type for draft model",
    },
    ParamSpec {
        flag: "--spec-draft-p-min",
        kind: ParamKind::Text,
        description: "minimum speculative decoding probability (greedy) (default: 0.00)",
    },
    ParamSpec {
        flag: "--spec-draft-p-split",
        kind: ParamKind::Text,
        description: "speculative decoding split probability (default: 0.10)",
    },
    ParamSpec {
        flag: "--spec-draft-poll",
        kind: ParamKind::Text,
        description: "Use polling to wait for draft model work (default: same as --poll)",
    },
    ParamSpec {
        flag: "--spec-draft-poll-batch",
        kind: ParamKind::Text,
        description: "Use polling to wait for draft model work (default: --poll-draft)",
    },
    ParamSpec {
        flag: "--spec-draft-prio",
        kind: ParamKind::Integer,
        description: "set draft process/thread priority : 0-normal, 1-medium, 2-high, 3-realtime (default: 0)",
    },
    ParamSpec {
        flag: "--spec-draft-prio-batch",
        kind: ParamKind::Integer,
        description: "set draft process/thread priority : 0-normal, 1-medium, 2-high, 3-realtime (default: 0)",
    },
    ParamSpec {
        flag: "--spec-draft-sampling",
        kind: ParamKind::Text,
        description: "how the draft is sampled: greedy takes its argmax, probabilistic samples it and has the target verify by",
    },
    ParamSpec {
        flag: "--spec-draft-threads",
        kind: ParamKind::Integer,
        description: "number of threads to use during generation (default: same as --threads)",
    },
    ParamSpec {
        flag: "--spec-draft-threads-batch",
        kind: ParamKind::Integer,
        description: "number of threads to use during batch and prompt processing (default: same as --threads-draft)",
    },
    ParamSpec {
        flag: "--spec-draft-type-k",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for K for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "--spec-draft-type-v",
        kind: ParamKind::Choice(&["f32", "f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "q4_1"]),
        description: "KV cache data type for V for the draft model allowed values: f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k-min-hits",
        kind: ParamKind::Integer,
        description: "minimum hits for ngram-map-k speculative decoding (default: 1)",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k-size-m",
        kind: ParamKind::Integer,
        description: "ngram size M for ngram-map-k speculative decoding, length of draft m-gram (default: 48)",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k-size-n",
        kind: ParamKind::Integer,
        description: "ngram size N for ngram-map-k speculative decoding, length of lookup n-gram (default: 12)",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k4v-min-hits",
        kind: ParamKind::Integer,
        description: "minimum hits for ngram-map-k4v speculative decoding (default: 1)",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k4v-size-m",
        kind: ParamKind::Integer,
        description: "ngram size M for ngram-map-k4v speculative decoding, length of draft m-gram (default: 48)",
    },
    ParamSpec {
        flag: "--spec-ngram-map-k4v-size-n",
        kind: ParamKind::Integer,
        description: "ngram size N for ngram-map-k4v speculative decoding, length of lookup n-gram (default: 12)",
    },
    ParamSpec {
        flag: "--spec-ngram-min-hits",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use the respective --spec-ngram-*-min-hits",
    },
    ParamSpec {
        flag: "--spec-ngram-mod-n-match",
        kind: ParamKind::Integer,
        description: "ngram-mod lookup length (default: 24)",
    },
    ParamSpec {
        flag: "--spec-ngram-mod-n-max",
        kind: ParamKind::Integer,
        description: "maximum number of ngram tokens to use for ngram-based speculative decoding (default: 64)",
    },
    ParamSpec {
        flag: "--spec-ngram-mod-n-min",
        kind: ParamKind::Integer,
        description: "minimum number of ngram tokens to use for ngram-based speculative decoding (default: 48)",
    },
    ParamSpec {
        flag: "--spec-ngram-simple-min-hits",
        kind: ParamKind::Integer,
        description: "minimum hits for ngram-simple speculative decoding (default: 1)",
    },
    ParamSpec {
        flag: "--spec-ngram-simple-size-m",
        kind: ParamKind::Integer,
        description: "ngram size M for ngram-simple speculative decoding, length of draft m-gram (default: 48)",
    },
    ParamSpec {
        flag: "--spec-ngram-simple-size-n",
        kind: ParamKind::Integer,
        description: "ngram size N for ngram-simple speculative decoding, length of lookup n-gram (default: 12)",
    },
    ParamSpec {
        flag: "--spec-ngram-size-m",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use the respective --spec-ngram-*-size-m",
    },
    ParamSpec {
        flag: "--spec-ngram-size-n",
        kind: ParamKind::Integer,
        description: "the argument has been removed. use the respective --spec-ngram-*-size-n or --spec-ngram-mod-n-match",
    },
    ParamSpec {
        flag: "--spec-synth-len",
        kind: ParamKind::Text,
        description: "target mean synthetic acceptance length, including the target token (benchmarking only)",
    },
    ParamSpec {
        flag: "--spec-synth-rates",
        kind: ParamKind::Text,
        description: "comma-separated unconditional per-position synthetic acceptance probabilities (benchmarking only)",
    },
    ParamSpec {
        flag: "--spec-type",
        kind: ParamKind::Text,
        description: "comma-separated list of types of speculative decoding to use (default: none)",
    },
    ParamSpec {
        flag: "--special",
        kind: ParamKind::NoValue,
        description: "special tokens output enabled (default: false)",
    },
    ParamSpec {
        flag: "--split-mode",
        kind: ParamKind::Text,
        description: "how to split the model across multiple GPUs, one of: - none: use one GPU only - layer (default): split layers",
    },
    ParamSpec {
        flag: "--spm-infill",
        kind: ParamKind::NoValue,
        description: "use Suffix/Prefix/Middle pattern for infill (instead of Prefix/Suffix/Middle) as some models prefer this.",
    },
    ParamSpec {
        flag: "-sps",
        kind: ParamKind::Text,
        description: "how much the prompt of a request must match the prompt of a slot in order to use that slot (default: 0.10,",
    },
    ParamSpec {
        flag: "--sse-ping-interval",
        kind: ParamKind::Integer,
        description: "server SSE ping interval in seconds (-1 = disabled, default: 30)",
    },
    ParamSpec {
        flag: "--ssl-cert-file",
        kind: ParamKind::Text,
        description: "path to file a PEM-encoded SSL certificate",
    },
    ParamSpec {
        flag: "--ssl-key-file",
        kind: ParamKind::Text,
        description: "path to file a PEM-encoded SSL private key",
    },
    ParamSpec {
        flag: "--swa-checkpoints",
        kind: ParamKind::Integer,
        description: "max number of context checkpoints to create per slot (default: 32)[(more",
    },
    ParamSpec {
        flag: "--swa-full",
        kind: ParamKind::NoValue,
        description: "use full-size SWA cache (default: false) [(more",
    },
    ParamSpec {
        flag: "-t",
        kind: ParamKind::Integer,
        description: "number of CPU threads to use during generation (default: -1)",
    },
    ParamSpec {
        flag: "--tags",
        kind: ParamKind::Text,
        description: "set model tags, comma-separated (informational, not used for routing)",
    },
    ParamSpec {
        flag: "-tb",
        kind: ParamKind::Integer,
        description: "number of threads to use during batch and prompt processing (default: same as --threads)",
    },
    ParamSpec {
        flag: "-tbd",
        kind: ParamKind::Integer,
        description: "number of threads to use during batch and prompt processing (default: same as --threads-draft)",
    },
    ParamSpec {
        flag: "-td",
        kind: ParamKind::Integer,
        description: "number of threads to use during generation (default: same as --threads)",
    },
    ParamSpec {
        flag: "--temp",
        kind: ParamKind::Float,
        description: "temperature (default: 0.80)",
    },
    ParamSpec {
        flag: "--temperature",
        kind: ParamKind::Float,
        description: "temperature (default: 0.80)",
    },
    ParamSpec {
        flag: "--tensor-split",
        kind: ParamKind::Text,
        description: "fraction of the model to offload to each GPU, comma-separated list of proportions, e.g. 3,1",
    },
    ParamSpec {
        flag: "--threads",
        kind: ParamKind::Integer,
        description: "number of CPU threads to use during generation (default: -1)",
    },
    ParamSpec {
        flag: "--threads-batch",
        kind: ParamKind::Integer,
        description: "number of threads to use during batch and prompt processing (default: same as --threads)",
    },
    ParamSpec {
        flag: "--threads-batch-draft",
        kind: ParamKind::Integer,
        description: "number of threads to use during batch and prompt processing (default: same as --threads-draft)",
    },
    ParamSpec {
        flag: "--threads-draft",
        kind: ParamKind::Integer,
        description: "number of threads to use during generation (default: same as --threads)",
    },
    ParamSpec {
        flag: "--threads-http",
        kind: ParamKind::Integer,
        description: "number of threads used to process HTTP requests (default: -1)",
    },
    ParamSpec {
        flag: "--timeout",
        kind: ParamKind::Integer,
        description: "server read/write timeout in seconds (default: 3600)",
    },
    ParamSpec {
        flag: "-to",
        kind: ParamKind::Integer,
        description: "server read/write timeout in seconds (default: 3600)",
    },
    ParamSpec {
        flag: "--tools",
        kind: ParamKind::Text,
        description: "experimental: whether to enable built-in tools for AI agents - do not enable in untrusted environments",
    },
    ParamSpec {
        flag: "--tools-runtime",
        kind: ParamKind::Text,
        description: "experimental: run tools in a separate runtime environment (default: none, use host environment) available",
    },
    ParamSpec {
        flag: "--top-k",
        kind: ParamKind::Integer,
        description: "top-k sampling (default: 40, 0 = disabled)",
    },
    ParamSpec {
        flag: "--top-n-sigma",
        kind: ParamKind::Float,
        description: "top-n-sigma sampling (default: -1.00, -1.0 = disabled)",
    },
    ParamSpec {
        flag: "--top-nsigma",
        kind: ParamKind::Float,
        description: "top-n-sigma sampling (default: -1.00, -1.0 = disabled)",
    },
    ParamSpec {
        flag: "--top-p",
        kind: ParamKind::Float,
        description: "top-p sampling (default: 0.95, 1.0 = disabled)",
    },
    ParamSpec {
        flag: "-ts",
        kind: ParamKind::Text,
        description: "fraction of the model to offload to each GPU, comma-separated list of proportions, e.g. 3,1",
    },
    ParamSpec {
        flag: "--tts-lang",
        kind: ParamKind::Text,
        description: "language (ISO 639-1) for audio generation see docs/multimodal/tts.md for per-model usage notes",
    },
    ParamSpec {
        flag: "--tts-voice",
        kind: ParamKind::Text,
        description: "voice for audio generation (model-dependent) see docs/multimodal/tts.md for per-model usage notes",
    },
    ParamSpec {
        flag: "--typical",
        kind: ParamKind::Float,
        description: "locally typical sampling, parameter p (default: 1.00, 1.0 = disabled)",
    },
    ParamSpec {
        flag: "--typical-p",
        kind: ParamKind::Float,
        description: "locally typical sampling, parameter p (default: 1.00, 1.0 = disabled)",
    },
    ParamSpec {
        flag: "-ub",
        kind: ParamKind::Integer,
        description: "physical maximum batch size (default: 512)",
    },
    ParamSpec {
        flag: "--ubatch-size",
        kind: ParamKind::Integer,
        description: "physical maximum batch size (default: 512)",
    },
    ParamSpec {
        flag: "--ui",
        kind: ParamKind::NoValue,
        description: "whether to enable Llama Chat, the built-in chat app (default: enabled)",
    },
    ParamSpec {
        flag: "--ui-agent",
        kind: ParamKind::NoValue,
        description: "deprecated and ignored: Llama Chat offers the browser's tools and MCP servers on any llama-server",
    },
    ParamSpec {
        flag: "--ui-config",
        kind: ParamKind::Text,
        description: "JSON that provides default UI settings (overrides UI defaults)",
    },
    ParamSpec {
        flag: "--ui-config-file",
        kind: ParamKind::Text,
        description: "JSON file that provides default UI settings (overrides UI defaults)",
    },
    ParamSpec {
        flag: "--ui-mcp-proxy",
        kind: ParamKind::NoValue,
        description: "experimental: whether to enable MCP CORS proxy, for Llama Chat to reach public MCP servers without CORS",
    },
    ParamSpec {
        flag: "--ui-mcp-proxy-allow-private-urls",
        kind: ParamKind::NoValue,
        description: "allow the MCP CORS proxy to reach local or private addresses (e.g. MCP servers on localhost or LAN) - anyone",
    },
    ParamSpec {
        flag: "--usage",
        kind: ParamKind::NoValue,
        description: "print usage and exit",
    },
    ParamSpec {
        flag: "-v",
        kind: ParamKind::NoValue,
        description: "Set verbosity level to infinity (i.e. log all messages, useful for debugging)",
    },
    ParamSpec {
        flag: "--verbose",
        kind: ParamKind::NoValue,
        description: "Set verbosity level to infinity (i.e. log all messages, useful for debugging)",
    },
    ParamSpec {
        flag: "--verbosity",
        kind: ParamKind::Integer,
        description: "Set the verbosity threshold. Messages with a higher verbosity will be ignored. Values: - 0: generic output -",
    },
    ParamSpec {
        flag: "--video-ffmpeg-dir",
        kind: ParamKind::Text,
        description: "path to the directory containing ffmpeg and ffprobe (default: search in PATH)",
    },
    ParamSpec {
        flag: "--video-fps",
        kind: ParamKind::Float,
        description: "target video frame rate (default: 4.0)",
    },
    ParamSpec {
        flag: "--video-timestamp-interval",
        kind: ParamKind::Integer,
        description: "interval in milliseconds between text timestamps (default: 5000)",
    },
    ParamSpec {
        flag: "--vision-gemma-12b-default",
        kind: ParamKind::NoValue,
        description: "use Gemma 3 12B QAT (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--vision-gemma-4b-default",
        kind: ParamKind::NoValue,
        description: "use Gemma 3 4B QAT (note: can download weights from the internet)",
    },
    ParamSpec {
        flag: "--warmup",
        kind: ParamKind::NoValue,
        description: "whether to perform warmup with an empty run (default: enabled)",
    },
    ParamSpec {
        flag: "--webui",
        kind: ParamKind::NoValue,
        description: "whether to enable Llama Chat, the built-in chat app (default: enabled)",
    },
    ParamSpec {
        flag: "--webui-config",
        kind: ParamKind::Text,
        description: "JSON that provides default UI settings (overrides UI defaults)",
    },
    ParamSpec {
        flag: "--webui-config-file",
        kind: ParamKind::Text,
        description: "JSON file that provides default UI settings (overrides UI defaults)",
    },
    ParamSpec {
        flag: "--webui-mcp-proxy",
        kind: ParamKind::NoValue,
        description: "experimental: whether to enable MCP CORS proxy, for Llama Chat to reach public MCP servers without CORS",
    },
    ParamSpec {
        flag: "--xtc-probability",
        kind: ParamKind::Float,
        description: "xtc probability (default: 0.00, 0.0 = disabled)",
    },
    ParamSpec {
        flag: "--xtc-threshold",
        kind: ParamKind::Float,
        description: "xtc threshold (default: 0.10, 1.0 = disabled)",
    },
    ParamSpec {
        flag: "--yarn-attn-factor",
        kind: ParamKind::Float,
        description: "YaRN: scale sqrt(t) or attention magnitude (default: -1.00)",
    },
    ParamSpec {
        flag: "--yarn-beta-fast",
        kind: ParamKind::Float,
        description: "YaRN: low correction dim or beta (default: -1.00)",
    },
    ParamSpec {
        flag: "--yarn-beta-slow",
        kind: ParamKind::Float,
        description: "YaRN: high correction dim or alpha (default: -1.00)",
    },
    ParamSpec {
        flag: "--yarn-ext-factor",
        kind: ParamKind::Float,
        description: "YaRN: extrapolation mix factor (default: -1.00, 0.0 = full interpolation)",
    },
    ParamSpec {
        flag: "--yarn-orig-ctx",
        kind: ParamKind::Integer,
        description: "YaRN: original context size of model (default: 0 = model training context size)",
    },
];

pub struct EnvSpec {
    pub name: &'static str,
    pub description: &'static str,
}

pub const ENV_VARS: &[EnvSpec] = &[
    EnvSpec {
        name: "CUDA_VISIBLE_DEVICES",
        description: "Restrict visible CUDA GPUs",
    },
    EnvSpec {
        name: "HF_TOKEN",
        description: "Hugging Face token for gated model downloads",
    },
    EnvSpec {
        name: "HIP_VISIBLE_DEVICES",
        description: "Restrict visible HIP GPUs",
    },
    EnvSpec {
        name: "LLAMA_API_KEY",
        description: "Sets --api-key",
    },
    EnvSpec {
        name: "LLAMA_ARG_ACT_TYPE",
        description: "Sets --act-type",
    },
    EnvSpec {
        name: "LLAMA_ARG_AGENT",
        description: "Sets -ag",
    },
    EnvSpec {
        name: "LLAMA_ARG_ALIAS",
        description: "Sets -a",
    },
    EnvSpec {
        name: "LLAMA_ARG_ALLOW_UNAUTHENTICATED_TOOLS",
        description: "Sets --allow-unauthenticated-tools",
    },
    EnvSpec {
        name: "LLAMA_ARG_API_KEY_FILE",
        description: "Sets --api-key-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_API_PREFIX",
        description: "Sets --api-prefix",
    },
    EnvSpec {
        name: "LLAMA_ARG_BACKEND_SAMPLING",
        description: "Sets -bs",
    },
    EnvSpec {
        name: "LLAMA_ARG_BATCH",
        description: "Sets -b",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_DISK",
        description: "Sets -cdisk",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_DISK_MAX_SIZE",
        description: "Sets --cache-disk-max-size",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_DISK_MIN_TOKENS",
        description: "Sets --cache-disk-min-tokens",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_IDLE_SLOTS",
        description: "Sets --cache-idle-slots",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_PROMPT",
        description: "Sets --cache-prompt",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_RAM",
        description: "Sets -cram",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_REUSE",
        description: "Sets --cache-reuse",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_TYPE_K",
        description: "Sets -ctk",
    },
    EnvSpec {
        name: "LLAMA_ARG_CACHE_TYPE_V",
        description: "Sets -ctv",
    },
    EnvSpec {
        name: "LLAMA_ARG_CHAT_INPUT_SPECIAL",
        description: "Sets --chat-input-special",
    },
    EnvSpec {
        name: "LLAMA_ARG_CHAT_TEMPLATE",
        description: "Sets --chat-template",
    },
    EnvSpec {
        name: "LLAMA_ARG_CHAT_TEMPLATE_FILE",
        description: "Sets --chat-template-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_CHAT_TEMPLATE_KWARGS",
        description: "Sets --chat-template-kwargs",
    },
    EnvSpec {
        name: "LLAMA_ARG_CHECKPOINT_MIN_SPACING_NT",
        description: "Sets -cms",
    },
    EnvSpec {
        name: "LLAMA_ARG_CONNECT",
        description: "Sets --connect",
    },
    EnvSpec {
        name: "LLAMA_ARG_CONNECT_CODE",
        description: "Sets --connect-code",
    },
    EnvSpec {
        name: "LLAMA_ARG_CONTEXT_SHIFT",
        description: "Sets --context-shift",
    },
    EnvSpec {
        name: "LLAMA_ARG_CONT_BATCHING",
        description: "Sets -cb",
    },
    EnvSpec {
        name: "LLAMA_ARG_CORS_CREDENTIALS",
        description: "Sets --cors-credentials",
    },
    EnvSpec {
        name: "LLAMA_ARG_CORS_HEADERS",
        description: "Sets --cors-headers",
    },
    EnvSpec {
        name: "LLAMA_ARG_CORS_METHODS",
        description: "Sets --cors-methods",
    },
    EnvSpec {
        name: "LLAMA_ARG_CORS_ORIGINS",
        description: "Sets --cors-origins",
    },
    EnvSpec {
        name: "LLAMA_ARG_CPU_MOE",
        description: "Sets -cmoe",
    },
    EnvSpec {
        name: "LLAMA_ARG_CTX_CHECKPOINTS",
        description: "Sets -ctxcp",
    },
    EnvSpec {
        name: "LLAMA_ARG_CTX_SIZE",
        description: "Sets -c",
    },
    EnvSpec {
        name: "LLAMA_ARG_DEVICE",
        description: "Sets -dev",
    },
    EnvSpec {
        name: "LLAMA_ARG_DOCKER_REPO",
        description: "Sets -dr",
    },
    EnvSpec {
        name: "LLAMA_ARG_DRAFT_MAX",
        description: "Sets --draft",
    },
    EnvSpec {
        name: "LLAMA_ARG_DRAFT_MIN",
        description: "Sets --draft-min",
    },
    EnvSpec {
        name: "LLAMA_ARG_EMBEDDINGS",
        description: "Sets --embedding",
    },
    EnvSpec {
        name: "LLAMA_ARG_ENDPOINT_METRICS",
        description: "Sets --metrics",
    },
    EnvSpec {
        name: "LLAMA_ARG_ENDPOINT_PROPS",
        description: "Sets --props",
    },
    EnvSpec {
        name: "LLAMA_ARG_ENDPOINT_SLOTS",
        description: "Sets --slots",
    },
    EnvSpec {
        name: "LLAMA_ARG_FIT",
        description: "Sets -fit",
    },
    EnvSpec {
        name: "LLAMA_ARG_FIT_CTX",
        description: "Sets -fitc",
    },
    EnvSpec {
        name: "LLAMA_ARG_FIT_TARGET",
        description: "Sets -fitt",
    },
    EnvSpec {
        name: "LLAMA_ARG_FLASH_ATTN",
        description: "Sets -fa",
    },
    EnvSpec {
        name: "LLAMA_ARG_FREQUENCY_PENALTY",
        description: "Sets --frequency-penalty",
    },
    EnvSpec {
        name: "LLAMA_ARG_HF_FILE",
        description: "Sets -hff",
    },
    EnvSpec {
        name: "LLAMA_ARG_HF_REPO",
        description: "Sets -hf",
    },
    EnvSpec {
        name: "LLAMA_ARG_HOST",
        description: "Sets --host",
    },
    EnvSpec {
        name: "LLAMA_ARG_IMAGE_MAX_TOKENS",
        description: "Sets --image-max-tokens",
    },
    EnvSpec {
        name: "LLAMA_ARG_IMAGE_MIN_TOKENS",
        description: "Sets --image-min-tokens",
    },
    EnvSpec {
        name: "LLAMA_ARG_JINJA",
        description: "Sets --jinja",
    },
    EnvSpec {
        name: "LLAMA_ARG_KV_OFFLOAD",
        description: "Sets -kvo",
    },
    EnvSpec {
        name: "LLAMA_ARG_KV_UNIFIED",
        description: "Sets -kvu",
    },
    EnvSpec {
        name: "LLAMA_ARG_KV_UNIFIED_PER_SLOT",
        description: "Sets --kv-unified-per-slot",
    },
    EnvSpec {
        name: "LLAMA_ARG_KV_UNIFIED_PREEMPT",
        description: "Sets --kv-unified-preempt",
    },
    EnvSpec {
        name: "LLAMA_ARG_LAZY_MODE",
        description: "Sets -lzm",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOAD_MODE",
        description: "Sets -lm",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_COLORS",
        description: "Sets --log-colors",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_FILE",
        description: "Sets --log-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_JSONL",
        description: "Sets --log-jsonl",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_PREFIX",
        description: "Sets --log-prefix",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_TIMESTAMPS",
        description: "Sets --log-timestamps",
    },
    EnvSpec {
        name: "LLAMA_ARG_LOG_VERBOSITY",
        description: "Sets -lv",
    },
    EnvSpec {
        name: "LLAMA_ARG_MAIN_GPU",
        description: "Sets -mg",
    },
    EnvSpec {
        name: "LLAMA_ARG_MCP_SERVERS_CONFIG",
        description: "Sets --mcp-servers-config",
    },
    EnvSpec {
        name: "LLAMA_ARG_MCP_SERVERS_JSON",
        description: "Sets --mcp-servers-json",
    },
    EnvSpec {
        name: "LLAMA_ARG_MEDIA_ALLOW_PRIVATE_URLS",
        description: "Sets --media-allow-private-urls",
    },
    EnvSpec {
        name: "LLAMA_ARG_MIN_P",
        description: "Sets --min-p",
    },
    EnvSpec {
        name: "LLAMA_ARG_MMPROJ",
        description: "Sets -mm",
    },
    EnvSpec {
        name: "LLAMA_ARG_MMPROJ_AUTO",
        description: "Sets --mmproj-auto",
    },
    EnvSpec {
        name: "LLAMA_ARG_MMPROJ_OFFLOAD",
        description: "Sets --mmproj-offload",
    },
    EnvSpec {
        name: "LLAMA_ARG_MMPROJ_URL",
        description: "Sets -mmu",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODEL",
        description: "Sets -m",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODELS_AUTOLOAD",
        description: "Sets --models-autoload",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODELS_DIR",
        description: "Sets --models-dir",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODELS_MAX",
        description: "Sets --models-max",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODELS_MEMORY_MARGIN",
        description: "Sets --models-memory-margin",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODELS_PRESET",
        description: "Sets --models-preset",
    },
    EnvSpec {
        name: "LLAMA_ARG_MODEL_URL",
        description: "Sets -mu",
    },
    EnvSpec {
        name: "LLAMA_ARG_MOE_CACHE_CPU_SHARE",
        description: "Sets --moe-cache-cpu-share",
    },
    EnvSpec {
        name: "LLAMA_ARG_MOE_CACHE_FIT",
        description: "Sets --moe-cache-fit",
    },
    EnvSpec {
        name: "LLAMA_ARG_MOE_CACHE_MIB",
        description: "Sets --moe-cache-mib",
    },
    EnvSpec {
        name: "LLAMA_ARG_MTMD_BATCH_MAX_TOKENS",
        description: "Sets --mtmd-batch-max-tokens",
    },
    EnvSpec {
        name: "LLAMA_ARG_NO_HOST",
        description: "Sets --no-host",
    },
    EnvSpec {
        name: "LLAMA_ARG_NUMA",
        description: "Sets --numa",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_CPU_FFN",
        description: "Sets -ncffn",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_CPU_MOE",
        description: "Sets -ncmoe",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_GPU_LAYERS",
        description: "Sets -ngl",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_GPU_LAYERS_DRAFT",
        description: "Sets --spec-draft-ngl",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_PARALLEL",
        description: "Sets -np",
    },
    EnvSpec {
        name: "LLAMA_ARG_N_PREDICT",
        description: "Sets -n",
    },
    EnvSpec {
        name: "LLAMA_ARG_OFFLINE",
        description: "Sets --offline",
    },
    EnvSpec {
        name: "LLAMA_ARG_OVERRIDE_TENSOR",
        description: "Sets -ot",
    },
    EnvSpec {
        name: "LLAMA_ARG_PERF",
        description: "Sets --perf",
    },
    EnvSpec {
        name: "LLAMA_ARG_POOLING",
        description: "Sets --pooling",
    },
    EnvSpec {
        name: "LLAMA_ARG_PORT",
        description: "Sets --port",
    },
    EnvSpec {
        name: "LLAMA_ARG_PREFILL_ASSISTANT",
        description: "Sets --prefill-assistant",
    },
    EnvSpec {
        name: "LLAMA_ARG_PRESENCE_PENALTY",
        description: "Sets --presence-penalty",
    },
    EnvSpec {
        name: "LLAMA_ARG_PROMPT_HINTS",
        description: "Sets --prompt-hints",
    },
    EnvSpec {
        name: "LLAMA_ARG_REASONING",
        description: "Sets -rea",
    },
    EnvSpec {
        name: "LLAMA_ARG_REASONING_EFFORT",
        description: "Sets --reasoning-effort",
    },
    EnvSpec {
        name: "LLAMA_ARG_REASONING_PRESERVE",
        description: "Sets --reasoning-preserve",
    },
    EnvSpec {
        name: "LLAMA_ARG_REPACK",
        description: "Sets --repack",
    },
    EnvSpec {
        name: "LLAMA_ARG_REPEAT_PENALTY",
        description: "Sets --repeat-penalty",
    },
    EnvSpec {
        name: "LLAMA_ARG_RERANKING",
        description: "Sets --rerank",
    },
    EnvSpec {
        name: "LLAMA_ARG_REUSE_PORT",
        description: "Sets --reuse-port",
    },
    EnvSpec {
        name: "LLAMA_ARG_ROPE_FREQ_BASE",
        description: "Sets --rope-freq-base",
    },
    EnvSpec {
        name: "LLAMA_ARG_ROPE_FREQ_SCALE",
        description: "Sets --rope-freq-scale",
    },
    EnvSpec {
        name: "LLAMA_ARG_ROPE_SCALE",
        description: "Sets --rope-scale",
    },
    EnvSpec {
        name: "LLAMA_ARG_ROPE_SCALING_TYPE",
        description: "Sets --rope-scaling",
    },
    EnvSpec {
        name: "LLAMA_ARG_RPC",
        description: "Sets --rpc",
    },
    EnvSpec {
        name: "LLAMA_ARG_SERVICE_SOCK",
        description: "Sets --service-sock",
    },
    EnvSpec {
        name: "LLAMA_ARG_SHARD",
        description: "Sets --ple",
    },
    EnvSpec {
        name: "LLAMA_ARG_SKIP_CHAT_PARSING",
        description: "Sets --skip-chat-parsing",
    },
    EnvSpec {
        name: "LLAMA_ARG_SLOT_SAVE_PATH",
        description: "Sets --slot-save-path",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_BACKEND_SAMPLING",
        description: "Sets --spec-draft-backend-sampling",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_CACHE_TYPE_K",
        description: "Sets --spec-draft-type-k",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_CACHE_TYPE_V",
        description: "Sets --spec-draft-type-v",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_CPU_MOE",
        description: "Sets --spec-draft-cpu-moe",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_HF_REPO",
        description: "Sets --spec-draft-hf",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_MODEL",
        description: "Sets --spec-draft-model",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_N_CPU_MOE",
        description: "Sets --spec-draft-n-cpu-moe",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_N_MAX",
        description: "Sets --spec-draft-n-max",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_N_MIN",
        description: "Sets --spec-draft-n-min",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_N_UBATCH",
        description: "Sets --spec-draft-n-ubatch",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_P_MIN",
        description: "Sets --spec-draft-p-min",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_P_SPLIT",
        description: "Sets --spec-draft-p-split",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_DRAFT_SAMPLING",
        description: "Sets --spec-draft-sampling",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_SYNTH_LEN",
        description: "Sets --spec-synth-len",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_SYNTH_RATES",
        description: "Sets --spec-synth-rates",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPEC_TYPE",
        description: "Sets --spec-type",
    },
    EnvSpec {
        name: "LLAMA_ARG_SPLIT_MODE",
        description: "Sets -sm",
    },
    EnvSpec {
        name: "LLAMA_ARG_SSE_PING_INTERVAL",
        description: "Sets --sse-ping-interval",
    },
    EnvSpec {
        name: "LLAMA_ARG_SSL_CERT_FILE",
        description: "Sets --ssl-cert-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_SSL_KEY_FILE",
        description: "Sets --ssl-key-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_STATIC_PATH",
        description: "Sets --path",
    },
    EnvSpec {
        name: "LLAMA_ARG_SWA_FULL",
        description: "Sets --swa-full",
    },
    EnvSpec {
        name: "LLAMA_ARG_TAGS",
        description: "Sets --tags",
    },
    EnvSpec {
        name: "LLAMA_ARG_TEMPERATURE",
        description: "Sets --temp",
    },
    EnvSpec {
        name: "LLAMA_ARG_TENSOR_SPLIT",
        description: "Sets -ts",
    },
    EnvSpec {
        name: "LLAMA_ARG_THINK",
        description: "Sets --reasoning-format",
    },
    EnvSpec {
        name: "LLAMA_ARG_THINK_BUDGET",
        description: "Sets --reasoning-budget",
    },
    EnvSpec {
        name: "LLAMA_ARG_THINK_BUDGET_MESSAGE",
        description: "Sets --reasoning-budget-message",
    },
    EnvSpec {
        name: "LLAMA_ARG_THREADS",
        description: "Sets -t",
    },
    EnvSpec {
        name: "LLAMA_ARG_THREADS_HTTP",
        description: "Sets --threads-http",
    },
    EnvSpec {
        name: "LLAMA_ARG_TIMEOUT",
        description: "Sets -to",
    },
    EnvSpec {
        name: "LLAMA_ARG_TOOLS",
        description: "Sets --tools",
    },
    EnvSpec {
        name: "LLAMA_ARG_TOOLS_RUNTIME",
        description: "Sets --tools-runtime",
    },
    EnvSpec {
        name: "LLAMA_ARG_TOP_K",
        description: "Sets --top-k",
    },
    EnvSpec {
        name: "LLAMA_ARG_TOP_P",
        description: "Sets --top-p",
    },
    EnvSpec {
        name: "LLAMA_ARG_UBATCH",
        description: "Sets -ub",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI",
        description: "Sets --ui",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI_AGENT",
        description: "Sets --ui-agent",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI_CONFIG",
        description: "Sets --ui-config",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI_CONFIG_FILE",
        description: "Sets --ui-config-file",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI_MCP_PROXY",
        description: "Sets --ui-mcp-proxy",
    },
    EnvSpec {
        name: "LLAMA_ARG_UI_MCP_PROXY_ALLOW_PRIVATE_URLS",
        description: "Sets --ui-mcp-proxy-allow-private-urls",
    },
    EnvSpec {
        name: "LLAMA_ARG_VIDEO_FFMPEG_DIR",
        description: "Sets --video-ffmpeg-dir",
    },
    EnvSpec {
        name: "LLAMA_ARG_VIDEO_FPS",
        description: "Sets --video-fps",
    },
    EnvSpec {
        name: "LLAMA_ARG_VIDEO_TIMESTAMP_INTERVAL",
        description: "Sets --video-timestamp-interval",
    },
    EnvSpec {
        name: "LLAMA_ARG_YARN_ATTN_FACTOR",
        description: "Sets --yarn-attn-factor",
    },
    EnvSpec {
        name: "LLAMA_ARG_YARN_BETA_FAST",
        description: "Sets --yarn-beta-fast",
    },
    EnvSpec {
        name: "LLAMA_ARG_YARN_BETA_SLOW",
        description: "Sets --yarn-beta-slow",
    },
    EnvSpec {
        name: "LLAMA_ARG_YARN_EXT_FACTOR",
        description: "Sets --yarn-ext-factor",
    },
    EnvSpec {
        name: "LLAMA_ARG_YARN_ORIG_CTX",
        description: "Sets --yarn-orig-ctx",
    },
    EnvSpec {
        name: "LLAMA_CACHE",
        description: "Model download cache directory",
    },
    EnvSpec {
        name: "MTMD_BACKEND_DEVICE",
        description: "Sets -mmdev",
    },
];

pub fn param_spec(flag: &str) -> Option<&'static ParamSpec> {
    CLI_PARAMS.iter().find(|spec| spec.flag == flag)
}

pub fn env_spec(name: &str) -> Option<&'static EnvSpec> {
    ENV_VARS.iter().find(|spec| spec.name == name)
}

pub fn validate_preset_input(input: &PresetInput) -> Result<(), String> {
    validate_cli_params(&input.cli_params)?;
    validate_env_vars(&input.environment_variables)
}

pub fn validate_cli_params(params: &[CliParam]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for param in params {
        let flag = param.flag.trim();
        if flag.is_empty() {
            return Err("parameter name must not be empty".to_string());
        }
        if seen.contains(&flag) {
            return Err(format!("duplicate parameter: {flag}"));
        }
        seen.push(flag);
        let Some(spec) = param_spec(flag) else {
            return Err(format!("unknown llama.cpp parameter: {flag}"));
        };
        let value = param
            .value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty());
        match spec.kind {
            ParamKind::NoValue => {
                if value.is_some() {
                    return Err(format!("{flag} takes no value"));
                }
            }
            ParamKind::Integer => match value {
                Some(v) if v.parse::<i64>().is_ok() => {}
                Some(v) => return Err(format!("{flag} expects an integer value, got {v:?}")),
                None => return Err(format!("{flag} requires an integer value")),
            },
            ParamKind::Float => match value {
                Some(v) if v.parse::<f64>().is_ok() => {}
                Some(v) => return Err(format!("{flag} expects a numeric value, got {v:?}")),
                None => return Err(format!("{flag} requires a numeric value")),
            },
            ParamKind::Text => {
                if value.is_none() {
                    return Err(format!("{flag} requires a value"));
                }
            }
            ParamKind::Choice(choices) => match value {
                Some(v) if choices.contains(&v) => {}
                Some(v) => {
                    return Err(format!(
                        "{flag} must be one of: {}, got {v:?}",
                        choices.join(", ")
                    ));
                }
                None => {
                    return Err(format!("{flag} requires one of: {}", choices.join(", ")));
                }
            },
        }
    }
    Ok(())
}

pub fn validate_env_vars(vars: &[EnvironmentVariable]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for var in vars {
        let name = var.name.trim();
        if name.is_empty() {
            return Err("environment variable name must not be empty".to_string());
        }
        if seen.contains(&name) {
            return Err(format!("duplicate environment variable: {name}"));
        }
        seen.push(name);
        if env_spec(name).is_none() {
            return Err(format!("unknown environment variable: {name}"));
        }
    }
    Ok(())
}
