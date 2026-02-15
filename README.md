# Rusty Bench

A rust utility to benchmark the performance of the CPU caches and RAM.

## Cache Hierarchy Basics

  - L1 Cache: 32-64KB, 4-5 cycle latency
  - L2 Cache: 256KB-1MB, 12-15 cycle latency
  - L3 Cache: 2-32MB, 30-50 cycle latency
  - Main Memory: 50-200 cycle latency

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

We use HugeTLB Pages to ensure that all test data lives in a contiguous piece of memory. This is
helpful for the prefetcher when performing sequential and strided tests. It also ensures that we
will not pollute the cache benchmark with TLB cache misses and their required page-walks. Because TLB
page size is generally smaller than the cache size (most L1s are at least 64K - standard TLB page
size is 4K) it is possible to have a situation where test data exists across multiple different TLB
pages, if not all pages are contained in the TLB cache memory, which you can't really guarantee, you
can have TLB Cache Misses when you do your pointer chasing. This will pollute the test because you
will incur extra wait time associated with TLB page lookups to find the physical address of the next
node pointer as it isn't readily available in the TLB.

For more info on hugepages see here: https://www.kernel.org/doc/Documentation/vm/hugetlbpage.txt

Note: It seems that on NUMA machines the kernel will try to distribute hugepages across all nodes
equally, we probably don't want that for the same reason we we don't want TLB cache misses. It also
seems that `numactl` commands may be ignored and kernel may not provide enough control over
placement of TLB pages into nodes? This seems odd and unlikely but if it is the case a potential
solution is to bring down all nodes except the one you desire to test. 

In NUMA, cross CPU communication incurs a cost similar to reading from a cache level below L3. This
has not been tested on a NUMA machine and it is unclear if binding to one NUMA node will also ensure
all TLB entires will be in the bound CPU. This needs to be verified or test results may be invalid
on NUMA machines. 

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


## Notes
- Due to the meaninglessness of the work being done by the benchmark -- fetch a node, do nothing
  with it, repeat thousands of times -- the compiler may try to optimize away some or all of the
  operations. Obviously this is unacceptable as it would taint the test so we use rust's
  core::hint::black_box which hints to the compiler to be maximally pessimistic about optimizations.
  However, this is not a guarantee -- see black_box docs for more info.

- Function calls will cause memory read/write ops as data is pushed/popped from callstack. This has
  the potential to pollute benchmark or inadvertently alter cache contents. For this reason, inline
  functions must be used.
    - Instant::now() is safe because it does not access memory and does not have the ability to
      affect cache
    - Warming function may cause slight cache pollution but having warming separate ensures that
      compiler optimizations don't comingle warming/benchmarking code and taint the result. While we
      may have a few cache blocks that may get filled with non-test data
     

## Improvements
[ ] Use criterion-rs for stronger statistical confidence in tests
