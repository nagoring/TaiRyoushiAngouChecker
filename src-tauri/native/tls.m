#import <Foundation/Foundation.h>
#import <Security/Security.h>

// No cookies, credential store, cache, redirects or raw trace output.
@interface QCTrace : NSObject <NSURLSessionDataDelegate>
@property NSMutableData *body;
@property dispatch_semaphore_t done;
@property BOOL failed;
@end
@implementation QCTrace
- (instancetype)init {
    if ((self = [super init])) {
        _body = [NSMutableData data];
        _done = dispatch_semaphore_create(0);
    }
    return self;
}
- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)task
    didReceiveResponse:(NSURLResponse *)response
    completionHandler:(void (^)(NSURLSessionResponseDisposition))completion {
    BOOL valid = [response isKindOfClass:[NSHTTPURLResponse class]] &&
        [(NSHTTPURLResponse *)response statusCode] == 200;
    self.failed = !valid;
    completion(valid ? NSURLSessionResponseAllow : NSURLSessionResponseCancel);
}
- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)task
    didReceiveData:(NSData *)data {
    if (self.body.length + data.length > 65536) {
        self.failed = YES;
        [task cancel];
    } else {
        [self.body appendData:data];
    }
}
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
    willPerformHTTPRedirection:(NSHTTPURLResponse *)response newRequest:(NSURLRequest *)request
    completionHandler:(void (^)(NSURLRequest *))completion {
    self.failed = YES;
    completion(nil);
}
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
    didReceiveChallenge:(NSURLAuthenticationChallenge *)challenge
    completionHandler:(void (^)(NSURLSessionAuthChallengeDisposition, NSURLCredential *))completion {
    // System certificate verification only. Never supply client credentials.
    completion([challenge.protectionSpace.authenticationMethod isEqualToString:NSURLAuthenticationMethodServerTrust]
        ? NSURLSessionAuthChallengePerformDefaultHandling : NSURLSessionAuthChallengeCancelAuthenticationChallenge, nil);
}
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task didCompleteWithError:(NSError *)error {
    if (error != nil) self.failed = YES;
    dispatch_semaphore_signal(self.done);
}
@end

static int qc_extract_trace(NSData *body, char *output, size_t capacity) {
    NSString *text = [[NSString alloc] initWithData:body encoding:NSUTF8StringEncoding];
    if (!text) return 3;
    NSMutableArray<NSString *> *lines = [NSMutableArray array];
    for (NSString *line in [text componentsSeparatedByCharactersInSet:[NSCharacterSet newlineCharacterSet]]) {
        if ([line hasPrefix:@"kex="]) [lines addObject:line];
    }
    if (lines.count != 1 || ![lines[0] getCString:output maxLength:capacity encoding:NSUTF8StringEncoding]) return 3;
    return 0;
}

// Caller owns the fixed output buffer. Only a single kex line crosses the FFI boundary.
static int qc_trace_with_configuration(char *output, size_t capacity, NSURLSessionConfiguration *config) {
    @autoreleasepool {
        if (!output || capacity < 2) return 1;
        output[0] = 0;
        QCTrace *delegate = [QCTrace new];
        config.HTTPCookieStorage = nil;
        config.URLCredentialStorage = nil;
        config.URLCache = nil;
        config.HTTPShouldSetCookies = NO;
        config.requestCachePolicy = NSURLRequestReloadIgnoringLocalCacheData;
        config.timeoutIntervalForRequest = 12;
        config.timeoutIntervalForResource = 12;
        NSOperationQueue *queue = [NSOperationQueue new];
        queue.maxConcurrentOperationCount = 1;
        NSURLSession *session = [NSURLSession sessionWithConfiguration:config delegate:delegate delegateQueue:queue];
        NSURL *url = [NSURL URLWithString:@"https://www.cloudflare.com/cdn-cgi/trace"];
        [[session dataTaskWithURL:url] resume];
        BOOL timeout = dispatch_semaphore_wait(delegate.done, dispatch_time(DISPATCH_TIME_NOW, 15 * NSEC_PER_SEC)) != 0;
        [session invalidateAndCancel];
        if (timeout) return 2;
        if (delegate.failed) return 1;
        return qc_extract_trace(delegate.body, output, capacity);
    }
}

int qc_urlsession_trace(char *output, size_t capacity) {
    @autoreleasepool {
        return qc_trace_with_configuration(output, capacity, [NSURLSessionConfiguration ephemeralSessionConfiguration]);
    }
}
