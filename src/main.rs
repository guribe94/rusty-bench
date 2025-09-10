/// ###############################################################################################
///                                         rusty-bench
/// ###############################################################################################
///                                     _                     _
///                                   _|_|___________________|_|_
///                                  |__:_____________________:__|
///                                  |___________________________|
///                                  |__:_____________________:__|
///                                  |___________________________|
///                                    |_|___________________|_|
///                                   /__.___________________.__\
///                                  /__._____________________.__\
///                                 /_____________________________\
///                                    | |_|               |_| |
///                                    | |                   | |
///                                    | |                   | |
///                                    |_|                   |_|
///
///                                          Have a seat...
/// ###############################################################################################
///
use clap::Parser;
//use core::ptr::read_volatile;
use libc::{
    CPU_SET, CPU_ZERO, MAP_ANONYMOUS, MAP_FAILED, MAP_HUGETLB, MAP_PRIVATE, PROT_READ, PROT_WRITE,
    SCHED_FIFO, cpu_set_t, mmap, munmap, sched_param, sched_setaffinity, sched_setscheduler,
};
use std::{
    fs,
    hint::black_box, //Used to try to prevent compiler dead code elimination
    path::Path,
    sync::atomic::{Ordering, fence},
    time::{Duration, Instant},
};

//TODO: CHECK OUT THIS PACKAGE AND ADD CLI GRAPH WHEN RUNNING TEST
//https://docs.rs/textplots/latest/textplots/
//
//ALSO THIS ONE FOR MORE STATISTICALLY RIGOROUS BENCHING
//https://docs.rs/criterion/latest/criterion/

#[derive(Parser)]
#[command(name = "rusty-bench")]
#[command(version = "1.0")]
#[command(about = "Test the caches...", long_about = None)]
struct Args {
    /// Cache level to benchmark (1, 2, 3)
    #[arg(short, long, default_value = "1")]
    #[arg(value_parser = clap::value_parser!(u8).range(1..=3))]
    level: u8,

    //    /// Number of warmup iterations to run
    //    #[arg(short, long, default_value = "1000")]
    //    warmup_iterations: usize,
    /// Number of iterations per run
    #[arg(short, long, default_value = "10_000")]
    iterations: usize,

    /// Number of runs for statistical analysis
    #[arg(short, long, default_value = "30")]
    runs: usize,
    //    #[arg(short, long, value_enum, default_value = "sequential")]
    //    pattern: StridePatternArg,

    //    #[arg(short = 'S', long, default_value = "2")]
    //    #[arg(required_if_eq("pattern", "strided"))]
    //    stride_width: Option<usize>,

    //NOTE: Right now we only support huge pages and warming, this is better anyway. don't give options
    // WARNING: Use huge pages for allocation otherwise you risk polluting tests with lookups
    //    #[arg(short = 'H', long)]
    //    no_huge_pages: bool,

    //    #[arg(short, long)]
    //    no_warm: bool,

    //    #[arg(short, long, default_value = "false")]
    //    use_simd: bool,
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum StridePatternArg {
    Sequential,
    Random,
    Strided,
    //    All,
}

// Convert to internal enum
impl From<StridePatternArg> for StridePattern {
    fn from(arg: StridePatternArg) -> Self {
        match arg {
            //            StridePatternArg::Sequential => StridePattern::All,
            StridePatternArg::Sequential => StridePattern::Sequential,
            StridePatternArg::Random => StridePattern::Random,
            StridePatternArg::Strided => StridePattern::Strided,
        }
    }
}

#[derive(Debug)]
enum StridePattern {
    Sequential,
    Random,
    Strided,
    //    All
}

pub struct CacheBenchmarkOptions {
    //pub test_target: String,
    pub iterations: usize, //  Number of times to chase pointers.
    pub samples: usize,    //  Number of times to run tests. Odd numbers here make life easier
    pub warmup_cycles: usize,
    //    pub use_huge_pages: bool,
    //    pub no_cache_warm: bool,
    pub cache_level: Option<u8>,
    // Cache-specific options
    pub stride_pattern: StridePattern,
    pub stride_width: usize,
}

//impl CacheBenchmarkOptions {
//    fn from_args(args: &Args) -> Self {
//        // Set stride_width only if pattern is Strided, otherwise use default
//        let stride_width = if let StridePatternArg::Strided = args.pattern {
//            args.stride_width.unwrap_or(2) // Default stride of 2 if not specified
//        } else {
//            1 // Doesn't matter for other patterns, but set to 1
//        };
//
//        Self {
//            test_target: format!("L{}", args.level),
//            iterations: args.iterations,
//            samples: args.runs,
//            //warmup_cycles: if args.warmup_iterations { warmup_iterations } else { 1000 },
//            warmup_cycles: 1000,
//            cache_level: Some(args.level),
//            stride_pattern: args.pattern.into(),
//            stride_width,
//        }
//    }
//}

trait BenchmarkOptions {
    fn iterations(&self) -> usize;
    fn samples(&self) -> usize;
    fn warmup_cycles(&self) -> usize;
    fn stride_width(&self) -> usize;
    fn cache_level(&self) -> Option<u8>;
    fn description(&self) -> String;
}

impl BenchmarkOptions for CacheBenchmarkOptions {
    fn iterations(&self) -> usize {
        self.iterations
    }
    fn samples(&self) -> usize {
        self.samples
    }
    fn stride_width(&self) -> usize {
        self.stride_width
    }
    fn warmup_cycles(&self) -> usize {
        self.warmup_cycles
    }
    fn cache_level(&self) -> Option<u8> {
        self.cache_level
    }

    // Override default implementation
    fn description(&self) -> String {
        format!(
            "Cache benchmark: {} iterations, level {}",
            self.iterations,
            self.cache_level().unwrap(),
        )
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    //    let args = Args::parse();
    //    let options = CacheBenchmarkOptions::from_args(&args);

    let options = CacheBenchmarkOptions {
        //test_target: format!("L{}", args.level),
        iterations: 10_000,
        samples: 25,
        warmup_cycles: 1000,
        cache_level: Some(1),
        stride_pattern: StridePattern::Sequential, // Add CLI arg for this
        stride_width: 2,
    };

    // Print the banner
    println!(
        r#"###############################################################################################
                                         rusty-bench
###############################################################################################
                                     _                     _
                                   _|_|___________________|_|_
                                  |__:_____________________:__|
                                  |___________________________|
                                  |__:_____________________:__|
                                  |___________________________|
                                    |_|___________________|_|
                                   /__.___________________.__\
                                  /__._____________________.__\
                                 /_____________________________\
                                    | |_|               |_| |
                                    | |                   | |
                                    | |                   | |
                                    |_|                   |_|

                                          Have a seat...
###############################################################################################"#
    );

    println!("Testing your caches...plz hold");

    // Detect available caches
    let caches = detect_available_caches().unwrap();

    // Find the target cache
    let target_cache = caches
        .iter()
        .find(|c| Some(c.level) == options.cache_level)
        .ok_or("Requested cache level not found")?;

    println!(
        "Testing {} cache: {}",
        target_cache.level,
        options.description()
    );

    // Prepare system for benchmarking
    prepare_for_benchmark();

    // Create allocator
    let allocator = CacheAlignedAllocator::new(target_cache.size, target_cache.line_size)?;

    // Run benchmark
    let results = benchmark_cache(&allocator, &options)?;

    //    println!(
    //        "Tested Cache L{} with {}",
    //        options.cache_level.to_string(), options.stride_pattern
    //    );
    //
    // Print results
    println!("Benchmark results:");
    println!("  Min: {:?}", results.min);
    println!("  Max: {:?}", results.max);
    println!("  Mean: {:?}", results.mean);
    println!("  Median: {:?}", results.median);
    println!("  Std Dev: {:.2} ns", results.std_dev);

    Ok(())
}

#[derive(Debug)]
struct Cache {
    level: u8,
    size: usize,
    cache_type: String, //  data/instruction/unified
    line_size: usize,   //  size in bytes
    number_sets: usize,
    ways_of_associativity: usize,
}

#[derive(Debug)]
struct BenchmarkResult {
    min: Duration,
    max: Duration,
    mean: Duration,
    median: Duration,
    std_dev: f64,
    values: Vec<Duration>,
}

impl BenchmarkResult {
    fn new(mut values: Vec<Duration>) -> Result<Self, Box<dyn std::error::Error>> {
        values.sort();

        let sum = values.iter().sum::<Duration>();
        let count = values.len() as u32;
        let mean = sum / count;

        let variance = values
            .iter()
            .map(|&d| {
                let diff = (d.as_nanos() as f64) - (mean.as_nanos() as f64);
                diff * diff
            })
            .sum::<f64>()
            / count as f64;

        let std_dev = variance.sqrt();

        Ok(BenchmarkResult {
            min: values[0],
            max: values[values.len() - 1],
            median: values[values.len() / 2],
            mean,
            std_dev,
            values,
        })
    }
}

//   We use constants from Numerical Recipes (a=1664525, c=1013904223, m=2^64) because they are
//   known to work well for 64-bit integers. We are using a fixed seed for reproducibility. This
//   means that the random sequence is the same every time, which is good for benchmarking because
//   it makes the results reproducible.
//
//   ** This is not cryptographically secure but we don't care because we are only trying to break
//   the hardware prefetching.**
//
//   - Minimal overhead: Only 2-3 instructions per random number
//   - No system calls: Avoids expensive OS RNG calls
//   - Deterministic: Same seed produces same sequence (good for reproducibility)
//   - Sufficient randomness: For cache thrashing, we don't need cryptographic rndomness
//   - Prefetcher-unfriendly: The sequence appears random to hardware prefetchers
struct LinearCongruentialGenerator {
    state: u64,
}

impl LinearCongruentialGenerator {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> usize {
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1012904223);
        self.state as usize
    }
}

// Test data is a linked list of these nodes where the Working Set Size (WSS) == sizeOf(cache)
//
// sizeof(Node) should == cache_line to avoid multiple read operations that can distort tests.
// Typical cache line size is 64 bytes so in most cases this works but will not work for all
// systems. For example, certain ARM CPUs use 128 byte cache lines.
//
//  Doing something like this works and is fine for most situations but hardcodes support for 64
//  byte cache lines. This is the standard size but isn't ideal.
//
//  This supports both 32 and 64 bit systems and for most cases works fine.
//
//#[repr(C, align(64))]
//struct Node {
//    next: usize,
//    padding: [u8; 64 - std::mem::size_of::<usize>()],
//}

//  ###############################################################################################
//  What is done below is to allow for dynamic cache_line sizes other than the standard 64 bytes.
//  With the CacheAlignedAllocator there is no need for Node above because ptrs are managed
//  manually and we don't care about the data -- we do care about the size of that data being
//  cache_line - sizeof(usize). <sizeof(cache_line) should also be ok but in practice makes pointer
//  math difficult and shouldn't be done.

/// mmap returns a page aligned memory segment, as long as sizeof(Node) == sizeof(cache_line) each
/// node will be properly cache aligned.
struct CacheAlignedAllocator {
    //  u8 is used instead of usize because it allows for more precise byte-level addressing which
    //  may be useful for cache lines that are not multiples of usize. Although in practice this is
    //  uncommon as 64 byte cache line is most common and sizeof(usize) == 64 bytes of x64 systems
    //  and when they aren't they are generally a power of 2.
    //
    //  ptr is a valid list head
    ptr: *mut u8,
    size: usize,
    cache_line_size: usize,
    num_nodes: usize,
}

impl CacheAlignedAllocator {
    fn new(size: usize, cache_line_size: usize) -> Result<Self, Box<dyn std::error::Error>> {
        if size == 0 || cache_line_size == 0 {
            return Err("size and cache_line_size must be greater than 0.".into());
        }

        if cache_line_size % std::mem::size_of::<usize>() != 0 {
            return Err(
                "Given Cache Line Size must be a multiple of pointer size otherwise test data will not be properly aligned.".into());
        }

        //  HugeTLB is necessary because we want all test data stored in the same TLB page to avoid
        //  the time penalty associated with TLB page misses and required page walks. Without
        //  HugeTLB pages, it's possible for test pointers to not be contained in TLB page
        //  requiring addional lookups that would distort the cache benchmark.
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                size,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS | MAP_HUGETLB,
                -1,
                0,
            )
        };

        if ptr == MAP_FAILED {
            return Err("Huge TLB page allocation failed.".into());
        }

        //  The only thing this is used for is holding the test linked list, init here so we don't
        //  have an extra step when using.

        let n = size / cache_line_size;

        for i in 0..n {
            unsafe {
                // Even though pointers are stored as usize (which is indeed the pointer width on the
                // system), when we do pointer arithmetic we want to work in terms of bytes. The type
                // *mut u8 is a pointer to a byte (8 bits). When we add an offset to a *mut u8, the
                // offset is in bytes.
                //
                // If we used *mut usize, then adding 1 to the pointer would advance by sizeof(usize)
                // bytes (e.g., 8 bytes on a 64-bit system). But we want to advance by the cache line
                // size, which might not be a multiple of usize (though in our code we enforce that
                // it is a multiple of usize). However, even if it is a multiple, we want to control
                // the offset in bytes.
                //
                // We just need to cast to a usize before treating it like a memory location.
                let node_ptr = (ptr as *mut u8).add(i * cache_line_size) as *mut usize;
                //  This just makes final next 0 because x % x == 0.
                //  This avoids potential OOB error.
                let next_idx = (i + 1) % n;
                // Will create a circularly linked list because nxt_ptr will point to node 0
                let next_ptr = (ptr as *mut u8).add(next_idx * cache_line_size) as *mut usize;
                // If there was a Node struct this would be like doing node.next because the next
                // node pointer lives in the first 8 bytes of the memory chunk. Therefore the
                // pointer to the start of each memory chunk (node) can be used directly as the
                // next node pointer.
                (*node_ptr) = next_ptr as usize;
            }
        }

        Ok(Self {
            ptr: ptr as *mut u8,
            size: size,
            cache_line_size: cache_line_size,
            num_nodes: n,
        })
    }

    fn get_node(&self, index: usize) -> *mut usize {
        unsafe {
            let nptr = self.ptr.add(index * self.cache_line_size);
            nptr as *mut usize
        }
    }

    fn get_head(&self) -> *mut usize {
        self.ptr as *mut usize
    }
}

impl Drop for CacheAlignedAllocator {
    fn drop(&mut self) {
        unsafe {
            munmap(self.ptr as *mut _, self.size);
        }
    }
}

fn benchmark_cache(
    tester: &CacheAlignedAllocator,
    options: &CacheBenchmarkOptions,
) -> Result<BenchmarkResult, Box<dyn std::error::Error>> {
    //  Dynamic dispatch required because every closure has a different type
    let benchmark_closure: Box<dyn Fn()> = match options.stride_pattern {
        StridePattern::Sequential => Box::new(|| {
            let mut cur = tester.get_head();
            for _ in 0..options.iterations {
                unsafe {
                    cur = *(cur) as *mut usize;
                    black_box(cur);
                }
            }
        }),

        StridePattern::Strided => Box::new(|| {
            let stride = options.stride_width;
            let mut idx = 0;
            for _ in 0..options.iterations {
                idx = (idx + stride) % tester.num_nodes;
                let node_ptr = tester.get_node(idx);
                unsafe {
                    black_box(*(node_ptr as *mut usize));
                }
            }
        }),

        StridePattern::Random => Box::new(|| {
            let mut rng = LinearCongruentialGenerator::new(12345);

            for _ in 0..options.iterations {
                let idx = rng.next() % tester.num_nodes;
                let node_ptr = tester.get_node(idx);
                unsafe {
                    black_box(*node_ptr);
                }
            }
        }),
        //StridePattern::All => Box::new(|| {()}),
    };

    //  Potential performance concerns related to dynamic dispatching of closures above but should be
    //  non issue because by time benchmark is called, match has been resolved so we know which closure
    //  we are using. There will be time associated with vtable lookup but this shouldn't affect
    //  benchmark because it will happen during warming. That said, each vtable lookup adds a small
    //  amount of overhead that could skew your results, especially when measuring cache performance at
    //  nanosecond scales.
    //
    //  This uses static dispatch for each closure.
    let results = run_benchmark(benchmark_closure, options);
    Ok(results)
}

#[cfg(target_os = "linux")]
fn detect_cache_info(cache_path: &str) -> Result<Cache, Box<dyn std::error::Error>> {
    //  Assume we are getting a path to a specific cache index like:
    //  /sys/devices/system/cpu/cpu0/cache/index0
    //  Obviously only works on Linux.
    let index_path = Path::new(cache_path);
    let level: u8 = fs::read_to_string(index_path.join("level"))?
        .trim()
        .parse()?;
    let cache_type = fs::read_to_string(index_path.join("type"))?
        .trim()
        .to_string();
    let size_str = fs::read_to_string(index_path.join("size"))?;
    let size: usize = parse_size(&size_str)?;
    let line_size: usize = fs::read_to_string(index_path.join("coherency_line_size"))?
        .trim()
        .parse()?;
    let number_sets: usize = fs::read_to_string(index_path.join("number_of_sets"))?
        .trim()
        .parse()?;
    let ways_of_associativity: usize =
        fs::read_to_string(index_path.join("ways_of_associativity"))?
            .trim()
            .parse()?;

    Ok(Cache {
        level,
        cache_type,
        size,
        line_size,
        number_sets,
        ways_of_associativity,
    })
}

#[cfg(target_os = "linux")]
fn detect_available_caches() -> Result<Vec<Cache>, Box<dyn std::error::Error>> {
    let cache_path = "/sys/devices/system/cpu/cpu0/cache";
    let mut caches = Vec::new();
    // Should get each index* dir -- typically index{0-4}
    for dir in fs::read_dir(cache_path)? {
        let dir = dir?;
        let path = dir.path();

        if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
            if file_name.starts_with("index") {
                match detect_cache_info(&path.to_string_lossy()) {
                    Ok(cache) => caches.push(cache),
                    Err(e) => eprintln!(
                        "Warning: Unable to detect some cache information from {}, {}",
                        path.display(),
                        e
                    ),
                }
            }
        }
    }

    Ok(caches)
}

fn parse_size(size_str: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let (num, unit) =
        size_str.split_at(size_str.find(char::is_alphabetic).unwrap_or(size_str.len()));

    let num: usize = num
        .trim()
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let multiplier = match unit.trim() {
        "K" => 1024,
        "M" => 1024 * 1024,
        "G" => 1024 * 1024 * 1024,
        _ => 1,
    };

    Ok(num * multiplier)
}

fn prepare_for_benchmark() {
    //Pin to single core
    set_affinity();
    //Disable Dynamic Voltage/Frequeny Scaling -- performance mode
    lock_cpu_freq();
    //Set real-time CPU affinity
    make_priority();
}

//#[needs_sudo]
#[cfg(target_os = "linux")]
fn lock_cpu_freq() {
    //TODO: manually set cpu_gov file. don't use command we can't guarentee exists
    //make no assumptions about distro
    //Can setting cpu_gov be done with no sudo?
    let governor = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .expect("Error reading governor");

    //    TODO: Make setting work properly but this needs sudo? We don't want to have to run
    //    benchmark as root.
    //    if governor.trim() != "performance" {
    //        std::fs::write(
    //            "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
    //            "performance",
    //        )
    //            .expect("Unable to set governor.");
    //    }
    //
    if governor.trim() == "performance" {
        println!("System in performance mode -- Dynamic Voltage/Frequency Scaling is disabled.")
    } else {
        println!("Dynamic Voltage/Frequency Scaling is enabled, this might skew test results.")
    }
}

#[cfg(target_os = "linux")]
fn make_priority() {
    //  WARNING:    Real-time priority can lock up system and make unresponsive.
    //  We don't want OS context switches that pollute test. Process shouldn't be nice.
    unsafe {
        let mut param: sched_param = std::mem::zeroed();
        param.sched_priority = 80; //Real Time Priority

        if sched_setscheduler(0, SCHED_FIFO, &param) != 0 {
            eprintln!("Unable to set real time priority. Are you root?");
        }
    }
}

fn set_affinity() {
    #[cfg(target_os = "linux")]
    //  TODO: Verify core exists -- for now we just always bind to 0
    unsafe {
        //  Due to defined size of cpu_set_t this only works for <=1024 CPUs -- like every
        //  computer?
        //  For >1024 we should reimplemnt using CPU_ALLOC...I have no computers with >1024 CPUs so
        //  I'm not doing this now.

        let mut set: cpu_set_t = std::mem::zeroed();
        CPU_ZERO(&mut set);
        //There should always be a core 0 because there must be at least one CPU
        //However real-time priority on a single cpu machine will cause the machine to lock until
        //the real time program executes -- this is normal as we prevent OS context switches.
        CPU_SET(0, &mut set);
        if sched_setaffinity(0, std::mem::size_of::<cpu_set_t>(), &set) != 0 {
            eprintln!("Unable to set CPU affinity. Are you root?");
        }
    }
}

fn flush_caches() {
    //NOTE: Possibly unneeded due to use of compiler fence in test?
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::_mm_mfence;
        _mm_mfence();
    }
}

//We do a warmup phase in the hopes that nodes will be loaded into cache prior to
//Goal is to fill cache_line so padding = cache_line - ptr_size
//Stop the compiler from optimizing so we don't pollute the readinga
//We may assume that stride test may be faster due to prefetching
#[inline(never)]
fn run_benchmark<F>(f: F, options: &CacheBenchmarkOptions) -> BenchmarkResult
where
    F: Fn() -> (),
{
    //  This can also be done but will result in dynamic dispatch for BenchmarkOptions which is slower
    //  due to vtable lookups. This isn't ideal for benchmarking purposes however it should happen
    //  outside of the timed section so shouldn't pollute test. Still we only have one type at the
    //  moment so we don't do this. Static dispatch results in fewer instructions.
    //fn run_benchmark<F: Fn()>(f: F, options: &dyn BenchmarkOptions) -> BenchmarkResult
    let warmup_cycles = options.warmup_cycles;
    let samples = options.samples;

    let mut tests = Vec::with_capacity(samples);

    // Warming -- load registers, ensure CPU freq locked, etc
    // We simply do the same ops we are testing without timing for a bit
    // Can test cold start by not doing this.
    for _ in 0..warmup_cycles {
        black_box(f());
        //  Possibly unnecessary to fence here but we want to ensure all warmup code finishes
        //  before timing starts.
        fence(Ordering::SeqCst);
    }

    // fence instead of compiler_fence to ensure that compiler and CPU do not reorder operations, as
    // opposed to a compiler fence that only offers compiler reorg protection. Unlike compiler
    // fence, fence corresponds to additional assembly output:
    // mfence       ;   on x86
    // dmb  ish     ;   on arm
    //
    // Hardware fence should also flsuh store buffers, invalidate cpu cache lines, ensure all
    // previous loads/stores are complete, and prevent operations from starting early.
    //
    // Ordering::SeqCst is the strongest memory ordering to guarantee global ordering plus all
    // other memory ordering guarentees.
    //
    // We include time code here too because we want the start and stop operations to be exactly
    // before and after the benchmark code for the most accuracy.

    for _ in 0..samples {
        fence(Ordering::SeqCst);
        let start = Instant::now();
        black_box(f());
        let duration = start.elapsed();
        fence(Ordering::SeqCst);

        tests.push(duration);
    }

    BenchmarkResult::new(tests).unwrap()
}
