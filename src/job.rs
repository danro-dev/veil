//! Un trabajo de Windows: todo lo que abre la escena vive y muere con él, con tope de memoria.
use std::{mem::size_of, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    System::{JobObjects::*, ProcessStatus::*, Threading::*},
};

/// Memoria comprometida que pueden sumar los procesos de una escena.
pub const MEMORY: usize = 1536 << 20;

pub struct Job(HANDLE);
unsafe impl Send for Job {}
/// Lo que gastaron todos los procesos juntos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spent {
    /// Segundos de procesador desde que empezó.
    pub cpu: f64,
    pub memory: u64,
}
impl Job {
    pub fn new(memory: usize) -> Option<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(null(), null()));
            if job.0.is_null() {
                return None;
            }
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_JOB_MEMORY;
            limits.JobMemoryLimit = memory;
            let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            let set = SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size,
            );
            (set != 0).then_some(job)
        }
    }
    /// El trabajo en el que está este mismo proceso. Lo pregunta `veil-scene`.
    #[allow(dead_code)]
    pub fn own() -> Self {
        Self(std::ptr::null_mut())
    }
    /// Tope de memoria, o cero si no hay trabajo. Lo pregunta `veil-scene`.
    #[allow(dead_code)]
    pub fn limit(&self) -> u64 {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectExtendedLimitInformation,
                (&mut limits as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                std::ptr::null_mut(),
            );
        }
        limits.JobMemoryLimit as u64
    }
    /// Mete un proceso recién creado. Sus hijos entran solos.
    pub fn take(&self, process: isize) -> bool {
        unsafe { AssignProcessToJobObject(self.0, process as HANDLE) != 0 }
    }
    pub fn processes(&self) -> Vec<u32> {
        // Cantidad anotada, cantidad en la lista y los identificadores.
        let mut list = [0usize; 1 + 64];
        unsafe {
            let size = size_of::<[usize; 65]>() as u32;
            let mut used = 0;
            QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                list.as_mut_ptr().cast(),
                size,
                &mut used,
            );
        }
        let n = (list[0] >> 32).min(64);
        list[1..1 + n].iter().map(|id| *id as u32).collect()
    }
    pub fn spent(&self) -> Spent {
        let mut out = Spent::default();
        unsafe {
            let mut sum = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            let size = size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32;
            QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                (&mut sum as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                size,
                std::ptr::null_mut(),
            );
            out.cpu = (sum.TotalUserTime + sum.TotalKernelTime) as f64 / 1e7;
            for id in self.processes() {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
                if process.is_null() {
                    continue;
                }
                let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
                let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                let data = (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast();
                if K32GetProcessMemoryInfo(process, data, size) != 0 {
                    out.memory += memory.PrivateUsage as u64
                }
                CloseHandle(process);
            }
        }
        out
    }
}
impl Drop for Job {
    /// Cerrarlo termina lo que quede adentro.
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
