// Process counters for a short comparison, without root or power management APIs.
#include <libproc.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>

int main(int argc, char **argv) {
  if (argc != 2) return 1;
  struct rusage_info_v6 info = {0};
  if (proc_pid_rusage(atoi(argv[1]), RUSAGE_INFO_V6, (rusage_info_t *)&info)) return 2;
  mach_timebase_info_data_t scale;
  mach_timebase_info(&scale);
  double cpu = (info.ri_user_time + info.ri_system_time) * (double)scale.numer / scale.denom / 1e9;
  printf("%.9f %llu %llu %llu\n", cpu, info.ri_phys_footprint,
         info.ri_energy_nj, info.ri_interrupt_wkups);
}
