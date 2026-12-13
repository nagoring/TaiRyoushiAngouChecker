// Offline ownership regression: never launch or signal a user's application.
#import "browser.m"
#include <assert.h>
#include <spawn.h>
#include <sys/wait.h>
int main(void) {
    @autoreleasepool {
        assert(qc_browser_app_launch(NULL, NULL, NULL) == NULL);
        assert(qc_browser_app_launch("/not-a-browser.app", "/not-a-browser", "[]") == NULL);
        posix_spawnattr_t attr;
        assert(posix_spawnattr_init(&attr) == 0);
        assert(posix_spawnattr_setflags(&attr, POSIX_SPAWN_SETPGROUP) == 0);
        assert(posix_spawnattr_setpgroup(&attr, 0) == 0);
        char *args[] = {"/bin/sleep", "30", NULL};
        char *environment[] = {NULL};
        pid_t child = 0;
        assert(posix_spawn(&child, args[0], NULL, &attr, args, environment) == 0);
        posix_spawnattr_destroy(&attr);
        struct proc_bsdinfo info = {0};
        assert(proc_pidinfo(child, PROC_PIDTBSDINFO, 0, &info, sizeof(info)) == sizeof(info));
        QCBrowser owned = {child, info.pbi_start_tvsec, info.pbi_start_tvusec};
        assert(qc_browser_app_running(&owned));
        QCBrowser forged = {child, info.pbi_start_tvsec + 1, info.pbi_start_tvusec};
        assert(!qc_browser_app_running(&forged));
        assert(qc_browser_app_stop(&forged) == 0);
        assert(kill(child, 0) == 0); // A mismatched identity must not kill even this test child.
        dispatch_semaphore_t reaped = dispatch_semaphore_create(0);
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0), ^{
            int status = 0;
            assert(waitpid(child, &status, 0) == child);
            assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGKILL);
            dispatch_semaphore_signal(reaped);
        });
        assert(qc_browser_app_stop(&owned) == 1);
        assert(dispatch_semaphore_wait(reaped, dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC)) == 0);
        assert(!qc_browser_app_running(&owned));
        puts("Browser launch ownership guard: invalid paths, stale identity and owned process cleanup verified");
    }
}
