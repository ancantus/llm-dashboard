param(
    [string]$Root = "$HOME\ai\llama.cpp",
    [string]$Cache = "$Root\models",
    [string]$Logs = "$Root\logs",
    [int]$ContextSize = 32768,
    [int]$Port = 11434,
    [string]$BindHost = "0.0.0.0"
)

# Set cache for models to avoid re-downloading
$env:LLAMA_CACHE = "$Cache"

llama serve `
    -hf bartowski/Qwen_Qwen3.5-35B-A3B-GGUF:Q4_K_M `
    --alias qwen35 `
    -c $ContextSize `
    -ngl 99 `
    -np 1 `
    --host $BindHost `
    --port $Port `
    --metrics `
    --moe-cache-fit
