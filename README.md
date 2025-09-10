# Rusty Bench

A rust utility to benchmark the performane of the CPU caches and RAM.

## CPU Benchmarker

We allocate a linked list of size S, where S is the size of the cache being tested, and each node,
N, is the cpu cache line size -- in practice each node is a pointer(8 byte on x64) + padding. 

We do this so that each list element can be read in/from cache in a single operation, due to one
list element == 1 cache_line AND so that all test data exists in the cache we are benchmarking, due
to sizeof(S) <= sizeof(cache). 

This means that we know that all accesses are coming from the cache we are interested in without
extra operations to move data between caches or reconstruct split-up data.

Example on x64 system with a 64 byte cache line (typical):

#[repr(align(64))]
struct Node {
  next: usize,      //    8 bytes on 64 bit system
  padding: [u8:54]  //    Doesn't matter what goes here as long as it's 54 bytes
}

The cache throughput is tested by doing a random pointer follow several thousand times and
calculating the average time per access. This works only if list and node are properly sized (as
described above) because this ensures that all elements exist in the cache being tested and cache
misses will not polute benchmark readings. 

While we also do a sequential access test, random pointer walk is preferred for more accurate
reading due to potential for prefetching during sequential access. For this reason, on some systems,
we may see sequential access be faster than random access.

The goal of the warming step is to load the entire list into cache. We can assume that there have
been no evictions during the timed reads because we are the only process on the core and the entire
working set fits in cache.

### Full Benchmark Process

1. Allocate aligned buffer
2. Initialize access pattern
3. Warm up caches (optional)
4. Flush caches (optional)
5. Disable interrupts (kernel module)
6. Start TSC timer
7. Execute access pattern
8. Stop timer
9. Calculate ns/access
10. Repeat x times for science
11. Compute median


### Potential Benchmark Pollution


## Notes
- Due to the meaninglessness of the work being done by the benchmark -- fetch a node, do nothing
  with it, repeat thousands of times -- the compiler may try to optimize away some or all of the
  operations. Obviously this is unacceptable as it would taint the test so we use rust's
  core::hint::black_box which hints to the compiler to be maximally pessimistic about optimizations.
  However, this is not a guarentee -- see black_box docs for more info.

- Function calls will cause memory read/write ops as data is pushed/popped from callstack. This has
  the potential to pollute benchmark or inadvertently alter cache contents. For this reason, inline
  functions must be used.
    - Instant::now() is safe because it does not access memory and does not
      have the ability to affect cache
    - Warming function may cause slight cache pollution but having warming
      separate ensures that compiler optimizations don't comingle warming/benchmarking code and
      taint the result. While we may have a few
      cache blocks that may get filled with non-test data
     

## Improvements
[]  Use criterion-rs for strpmger statostoca; cpmfodemce om tests
