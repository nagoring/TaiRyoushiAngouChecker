#import <AppKit/AppKit.h>
#include <errno.h>
#include <libproc.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

// LaunchServices is the normal macOS app launcher. Never execute a protected
// browser bundle directly or change a TCC setting. Own only a newly-created
// process group and bind it to the kernel process start time to prevent PID reuse.
typedef struct { pid_t pid; uint64_t sec, usec; } QCBrowser;
static BOOL qc_identity(QCBrowser *browser) {
    struct proc_bsdinfo info = {0};
    return proc_pidinfo(browser->pid, PROC_PIDTBSDINFO, 0, &info, sizeof(info)) == sizeof(info)
        && info.pbi_start_tvsec == browser->sec && info.pbi_start_tvusec == browser->usec
        && getpgid(browser->pid) == browser->pid;
}
int qc_browser_app_running(void *raw) {
    return raw && qc_identity(raw);
}
int qc_browser_app_stop(void *raw) {
    QCBrowser *browser = raw;
    if (!browser) return 1;
    if (qc_identity(browser)) kill(-browser->pid, SIGKILL);
    // If the leader already exited, never signal a potentially reused ID.
    for (int i = 0; i < 200; i++) {
        if (kill(-browser->pid, 0) == -1 && errno == ESRCH) return 1;
        usleep(10000);
    }
    return 0;
}
void qc_browser_app_release(void *raw) { free(raw); }

@interface QCBrowserLaunch : NSObject
@property dispatch_semaphore_t done;
@property BOOL cancelled;
@property (assign) QCBrowser *browser;
@end
@implementation QCBrowserLaunch
@end

void *qc_browser_app_launch(const char *bundlePath, const char *executablePath, const char *argsJSON) {
    @autoreleasepool {
        if (!bundlePath || !executablePath || !argsJSON || strnlen(argsJSON, 65537) > 65536) return NULL;
        NSURL *bundle = [NSURL fileURLWithPath:[NSString stringWithUTF8String:bundlePath] isDirectory:YES];
        NSURL *executable = [NSURL fileURLWithPath:[NSString stringWithUTF8String:executablePath]];
        NSBundle *metadata = [NSBundle bundleWithURL:bundle];
        if (!metadata || ![metadata.executableURL.URLByResolvingSymlinksInPath isEqual:executable.URLByResolvingSymlinksInPath]) return NULL;
        NSArray *args = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:argsJSON length:strlen(argsJSON)] options:0 error:NULL];
        if (![args isKindOfClass:[NSArray class]] || args.count > 64) return NULL;
        for (id value in args) if (![value isKindOfClass:[NSString class]]) return NULL;
        NSMutableSet<NSNumber *> *existing = [NSMutableSet set];
        for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
            [existing addObject:@(app.processIdentifier)];
        }
        NSWorkspaceOpenConfiguration *configuration = NSWorkspaceOpenConfiguration.configuration;
        configuration.createsNewApplicationInstance = YES;
        configuration.allowsRunningApplicationSubstitution = NO;
        configuration.activates = NO;
        configuration.addsToRecentItems = NO;
        configuration.promptsUserIfNeeded = NO;
        configuration.arguments = args;
        configuration.environment = @{ @"MOZ_CRASHREPORTER_DISABLE": @"1", @"MOZ_CRASHREPORTER_NO_REPORT": @"1" };
        QCBrowserLaunch *state = [QCBrowserLaunch new];
        state.done = dispatch_semaphore_create(0);
        [NSWorkspace.sharedWorkspace openApplicationAtURL:bundle configuration:configuration completionHandler:^(NSRunningApplication *app, NSError *error) {
            @autoreleasepool {
                QCBrowser *owned = NULL;
                BOOL isNew = app && !error && app.processIdentifier > 1
                    && ![existing containsObject:@(app.processIdentifier)]
                    && [app.executableURL.URLByResolvingSymlinksInPath isEqual:executable.URLByResolvingSymlinksInPath]
                    && [app.bundleURL.URLByResolvingSymlinksInPath isEqual:bundle.URLByResolvingSymlinksInPath];
                if (isNew) {
                    struct proc_bsdinfo info = {0};
                    if (getpgid(app.processIdentifier) == app.processIdentifier
                        && proc_pidinfo(app.processIdentifier, PROC_PIDTBSDINFO, 0, &info, sizeof(info)) == sizeof(info)) {
                        owned = calloc(1, sizeof(QCBrowser));
                        if (owned) { owned->pid = app.processIdentifier; owned->sec = info.pbi_start_tvsec; owned->usec = info.pbi_start_tvusec; }
                    }
                    if (!owned) [app forceTerminate];
                }
                BOOL cancelled;
                @synchronized (state) {
                    cancelled = state.cancelled;
                    if (!cancelled) state.browser = owned;
                }
                if (cancelled && owned) { qc_browser_app_stop(owned); free(owned); }
                dispatch_semaphore_signal(state.done);
            }
        }];
        if (dispatch_semaphore_wait(state.done, dispatch_time(DISPATCH_TIME_NOW, 12 * NSEC_PER_SEC))) {
            QCBrowser *late;
            @synchronized (state) { state.cancelled = YES; late = state.browser; state.browser = NULL; }
            if (late) { qc_browser_app_stop(late); free(late); }
            return NULL;
        }
        @synchronized (state) { QCBrowser *browser = state.browser; state.browser = NULL; return browser; }
    }
}
