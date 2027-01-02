use super::*;

#[test]
fn library_candidates_cover_platform_locations() {
    let candidates = library_candidates();
    assert!(!candidates.is_empty());
    #[cfg(unix)]
    assert!(
        candidates.iter().any(|path| path == "libnvidia-ml.so.1"),
        "{candidates:?}"
    );
    #[cfg(windows)]
    assert!(
        candidates.iter().any(|path| path.ends_with("nvml.dll")),
        "{candidates:?}"
    );
}

#[test]
fn windows_candidates_search_system32_and_driver_store() {
    let root = std::env::temp_dir().join(format!(
        "llm-dashboard-nvml-test-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let system32 = root.join("System32");
    let driver_dir = system32
        .join("DriverStore")
        .join("FileRepository")
        .join("nv_disp_example");
    std::fs::create_dir_all(&driver_dir).expect("create driver store fixture");
    std::fs::write(system32.join("nvml.dll"), "").expect("write system32 fixture");
    std::fs::write(driver_dir.join("nvml.dll"), "").expect("write driver fixture");
    let program_files = root.join("Program Files");

    let candidates =
        windows_library_candidates(Some(root.as_os_str()), Some(program_files.as_os_str()));

    assert_eq!(candidates[0], PathBuf::from("nvml.dll"));
    assert!(
        candidates.contains(&system32.join("nvml.dll")),
        "{candidates:?}"
    );
    assert!(
        candidates.contains(&driver_dir.join("nvml.dll")),
        "{candidates:?}"
    );
    assert!(
        candidates.contains(
            &program_files
                .join("NVIDIA Corporation")
                .join("NVSMI")
                .join("nvml.dll")
        ),
        "{candidates:?}"
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn gpu_sample_values_follow_metric_names() {
    let sample = GpuSample {
        utilization_percent: Some(42.0),
        memory_used_bytes: Some(1_073_741_824.0),
        ..GpuSample::default()
    };
    let values = sample.values();
    assert_eq!(values.len(), GPU_METRICS.len());
    let index = |name: &str| {
        GPU_METRICS
            .iter()
            .position(|candidate| *candidate == name)
            .expect("metric exists")
    };
    assert_eq!(values[index("gpu_utilization_percent")], Some(42.0));
    assert_eq!(
        values[index("gpu_memory_used_bytes")],
        Some(1_073_741_824.0)
    );
    // Unsupported measurements stay unavailable rather than reading zero.
    assert_eq!(values[index("gpu_power_watts")], None);
    assert_eq!(values[index("gpu_process_memory_used_bytes")], None);
}

#[test]
fn tracked_process_memory_sums_only_tracked_pids() {
    let processes = vec![(10, 100), (20, 200), (30, 300)];
    let tracked: HashSet<u32> = HashSet::from([10, 30]);
    assert_eq!(
        sum_tracked_process_memory(&processes, Some(&tracked)),
        Some(400.0)
    );
    // A tracked tree with no GPU presence is a real zero.
    let absent: HashSet<u32> = HashSet::from([99]);
    assert_eq!(
        sum_tracked_process_memory(&processes, Some(&absent)),
        Some(0.0)
    );
    assert_eq!(sum_tracked_process_memory(&processes, None), None);
    assert_eq!(
        sum_tracked_process_memory(&processes, Some(&HashSet::new())),
        None
    );
}

#[test]
fn sampler_returns_aligned_values_when_present() {
    let mut sampler = GpuSampler::new();
    let sample = sampler.sample(None);
    let values = sample.values();
    assert_eq!(values.len(), GPU_METRICS.len());
    assert!(values.iter().flatten().all(|value| value.is_finite()));
    eprintln!("gpu sample on this host: {sample:?}");
}
