// Read-only process accounting. Avoid ps/lsof forks at each sample.
#include <libproc.h>
#include <mach/mach_time.h>
#include <sys/resource.h>

int usage_sample(int pid, double *out) {
  struct rusage_info_v6 u = {0};
  struct proc_taskinfo task;
  struct proc_fdinfo files[4096];
  if (proc_pid_rusage(pid, RUSAGE_INFO_V6, (rusage_info_t *)&u) ||
      proc_pidinfo(pid, PROC_PIDTASKINFO, 0, &task, sizeof(task)) !=
          sizeof(task))
    return 1;
  int bytes = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, files, sizeof(files));
  if (bytes <= 0 || bytes == sizeof(files))
    return 2;
  mach_timebase_info_data_t scale;
  mach_timebase_info(&scale);
  out[0] = (u.ri_user_time + u.ri_system_time) * (double)scale.numer /
           scale.denom / 1e9;
  out[1] = u.ri_phys_footprint;
  out[2] = u.ri_resident_size;
  out[3] = u.ri_interrupt_wkups;
  out[4] = u.ri_pkg_idle_wkups;
  out[5] = u.ri_energy_nj;
  out[6] = task.pti_threadnum;
  out[7] = bytes / sizeof(*files);
  return 0;
}
