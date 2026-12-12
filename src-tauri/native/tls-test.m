// Offline test of the native boundary: never request a network URL.
#import "tls.m"
#include <assert.h>
static NSData *fixture;
static NSInteger status = 200;
@interface QCFixtureProtocol : NSURLProtocol
@end
@implementation QCFixtureProtocol
+ (BOOL)canInitWithRequest:(NSURLRequest *)request { return YES; }
+ (NSURLRequest *)canonicalRequestForRequest:(NSURLRequest *)request { return request; }
- (void)startLoading {
    assert([self.request.URL.absoluteString isEqualToString:@"https://www.cloudflare.com/cdn-cgi/trace"]);
    assert([self.request valueForHTTPHeaderField:@"Cookie"] == nil);
    assert([self.request valueForHTTPHeaderField:@"Authorization"] == nil);
    NSHTTPURLResponse *response = [[NSHTTPURLResponse alloc] initWithURL:self.request.URL statusCode:status HTTPVersion:@"HTTP/1.1" headerFields:@{}];
    [self.client URLProtocol:self didReceiveResponse:response cacheStoragePolicy:NSURLCacheStorageNotAllowed];
    [self.client URLProtocol:self didLoadData:fixture];
    [self.client URLProtocolDidFinishLoading:self];
}
- (void)stopLoading {}
@end
int main(void) {
    @autoreleasepool {
        char out[1024] = {0};
        NSData *data = [@"ip=192.0.2.1\nkex=X25519MLKEM768\n" dataUsingEncoding:NSUTF8StringEncoding];
        assert(qc_extract_trace(data, out, sizeof out) == 0);
        assert(strcmp(out, "kex=X25519MLKEM768") == 0);
        for (NSString *text in @[@"ip=192.0.2.1", @"kex=X25519\nkex=X25519MLKEM768", @"<html>error</html>"]) {
            assert(qc_extract_trace([text dataUsingEncoding:NSUTF8StringEncoding], out, sizeof out) == 3);
        }
        assert(qc_extract_trace(data, out, 4) == 3);
        // Drive the real URLSession delegate without external network access.
        NSURLSessionConfiguration *config = [NSURLSessionConfiguration ephemeralSessionConfiguration];
        config.protocolClasses = @[[QCFixtureProtocol class]];
        fixture = data;
        assert(qc_trace_with_configuration(out, sizeof out, config) == 0);
        assert(strcmp(out, "kex=X25519MLKEM768") == 0);
        assert(config.URLCredentialStorage == nil && config.URLCache == nil && config.HTTPCookieStorage == nil);
        fixture = [@"ip=192.0.2.1" dataUsingEncoding:NSUTF8StringEncoding];
        assert(qc_trace_with_configuration(out, sizeof out, config) == 3);
        fixture = data;
        status = 500;
        assert(qc_trace_with_configuration(out, sizeof out, config) == 1);
        status = 200;
        fixture = [NSMutableData dataWithLength:65537];
        assert(qc_trace_with_configuration(out, sizeof out, config) == 1);
        unsigned char invalid[] = { 0xff };
        assert(qc_extract_trace([NSData dataWithBytes:invalid length:1], out, sizeof out) == 3);
    }
    return 0;
}
