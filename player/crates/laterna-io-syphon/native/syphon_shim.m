// C ABI over the vendored Syphon core (vendor/syphon) for src/lib.rs of laterna-io-syphon. Compiled with ARC by build.rs.
#import <Foundation/Foundation.h>
#import <IOSurface/IOSurface.h>
#import "SyphonServerBase.h"
#import "SyphonClientBase.h"
#import "SyphonServerDirectory.h"

// SyphonSubclassing.h (not vendored: it uses framework-style imports)
@interface SyphonServerBase (CNSubclassing)
- (IOSurfaceRef)newSurfaceForWidth:(size_t)width height:(size_t)height options:(NSDictionary *)options;
- (void)publish;
@end
@interface SyphonClientBase (CNSubclassing)
- (IOSurfaceRef)newSurface;
- (void)updateFrameID;
@end

// ---- server --------------------------------------------------------------------------------------

void *cn_syphon_server_new(const char *name) {
    @autoreleasepool {
        SyphonServerBase *s = [[SyphonServerBase alloc] initWithName:[NSString stringWithUTF8String:name] options:nil];
        return s ? (__bridge_retained void *)s : NULL;
    }
}

/// The server's BGRA8 surface for this size (recreated when the size changes); caller CFReleases it.
IOSurfaceRef cn_syphon_server_surface(void *server, size_t width, size_t height) {
    @autoreleasepool {
        return [(__bridge SyphonServerBase *)server newSurfaceForWidth:width height:height options:nil];
    }
}

void cn_syphon_server_publish(void *server) {
    @autoreleasepool { [(__bridge SyphonServerBase *)server publish]; }
}

int cn_syphon_server_has_clients(void *server) {
    return [(__bridge SyphonServerBase *)server hasClients] ? 1 : 0;
}

void cn_syphon_server_free(void *server) {
    @autoreleasepool {
        SyphonServerBase *s = (__bridge_transfer SyphonServerBase *)server;
        [s stop];
    }
}

// ---- directory + client (diagnostics and, later, input) -----------------------------------------

/// Runs the current thread's run loop briefly: Syphon discovery uses distributed notifications.
void cn_syphon_pump(double seconds) {
    @autoreleasepool { CFRunLoopRunInMode(kCFRunLoopDefaultMode, seconds, false); }
}

/// Servers as "app name\tserver name\tuuid" lines (malloc'd, caller frees with cn_free).
char *cn_syphon_list(void) {
    @autoreleasepool {
        NSMutableString *out = [NSMutableString string];
        for (NSDictionary *d in [[SyphonServerDirectory sharedDirectory] servers]) {
            [out appendFormat:@"%@\t%@\t%@\n", d[SyphonServerDescriptionAppNameKey] ?: @"", d[SyphonServerDescriptionNameKey] ?: @"",
                d[SyphonServerDescriptionUUIDKey] ?: @""];
        }
        return strdup(out.UTF8String);
    }
}

void cn_free(void *p) { free(p); }

/// A client for the first server whose name (or "app name/server name") matches; NULL if none.
void *cn_syphon_client_new(const char *match) {
    @autoreleasepool {
        NSString *m = [NSString stringWithUTF8String:match];
        for (NSDictionary *d in [[SyphonServerDirectory sharedDirectory] servers]) {
            NSString *name = d[SyphonServerDescriptionNameKey] ?: @"", *app = d[SyphonServerDescriptionAppNameKey] ?: @"";
            if (m.length == 0 || [name isEqualToString:m] || [[NSString stringWithFormat:@"%@/%@", app, name] isEqualToString:m]) {
                SyphonClientBase *c = [[SyphonClientBase alloc] initWithServerDescription:d options:nil newFrameHandler:nil];
                return c.isValid ? (__bridge_retained void *)c : NULL;
            }
        }
        return NULL;
    }
}

int cn_syphon_client_has_new_frame(void *client) {
    return [(__bridge SyphonClientBase *)client hasNewFrame] ? 1 : 0;
}

/// The server's current surface (caller CFReleases it), or NULL before the first frame.
IOSurfaceRef cn_syphon_client_surface(void *client) {
    @autoreleasepool {
        SyphonClientBase *c = (__bridge SyphonClientBase *)client;
        IOSurfaceRef s = [c newSurface];
        [c updateFrameID];
        return s;
    }
}

void cn_syphon_client_free(void *client) {
    @autoreleasepool {
        SyphonClientBase *c = (__bridge_transfer SyphonClientBase *)client;
        [c stop];
    }
}
