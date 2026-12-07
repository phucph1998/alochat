#import <AppKit/AppKit.h>
#import <UserNotifications/UserNotifications.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
extern void zingalo_notification_receipt(const char *receipt, int code);

// Cocoa objects stay on the main queue. Generation invalidates queued sends synchronously.
static UNUserNotificationCenter *center;
static atomic_ullong generation = 1;
static NSMutableArray<NSString *> *actions;
static atomic_int permission = 0; // 0 loading, 1 not asked, 2 denied, 3 allowed, -1 unavailable
static atomic_int lastError = 0;
static atomic_uint delivered = 0;
static atomic_uint presented = 0;
static atomic_uint activated = 0;
static atomic_uint listed = 0;
static atomic_int badge = 0;

static void on_main(dispatch_block_t block) {
    if ([NSThread isMainThread]) block();
    else dispatch_async(dispatch_get_main_queue(), block);
}

static void refresh_settings(void) {
    [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *s) {
        int status = 0;
        switch (s.authorizationStatus) {
            case UNAuthorizationStatusNotDetermined: status = 1; break;
            case UNAuthorizationStatusDenied: status = 2; break;
            case UNAuthorizationStatusAuthorized:
            case UNAuthorizationStatusProvisional: status = 3; break;
        }
        atomic_store(&permission, status);
    }];
}

@interface ZingAloNotificationDelegate : NSObject <UNUserNotificationCenterDelegate>
@end
@implementation ZingAloNotificationDelegate
- (void)userNotificationCenter:(UNUserNotificationCenter *)c
      willPresentNotification:(UNNotification *)notification
        withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completion {
    (void)c;
    on_main(^{
        if ([notification.request.content.userInfo[@"generation"] unsignedLongLongValue] != atomic_load(&generation)) {
            completion(UNNotificationPresentationOptionNone);
            return;
        }
        atomic_fetch_add(&presented, 1);
        completion(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
    });
}
- (void)userNotificationCenter:(UNUserNotificationCenter *)c
 didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))completion {
    (void)c;
    on_main(^{
        NSDictionary *info = response.notification.request.content.userInfo;
        if ([info[@"generation"] unsignedLongLongValue] == atomic_load(&generation)
            && [response.actionIdentifier isEqualToString:UNNotificationDefaultActionIdentifier]) {
            NSString *route = info[@"route"];
            if ([route isKindOfClass:[NSString class]] && route.length) {
                if (actions.count >= 32) [actions removeObjectAtIndex:0];
                [actions addObject:route];
                atomic_fetch_add(&activated, 1);
                [NSApp activateIgnoringOtherApps:YES];
                for (NSWindow *window in NSApp.windows) {
                    if (window.isMiniaturized) [window deminiaturize:nil];
                    [window makeKeyAndOrderFront:nil];
                }
            }
        }
        completion();
    });
}
@end
static ZingAloNotificationDelegate *delegate;

void zalo_notifications_init(void) {
    on_main(^{
        if (delegate || atomic_load(&permission) == -1) return;
        if (![NSBundle mainBundle].bundleIdentifier.length) {
            atomic_store(&permission, -1);
            return;
        }
        @try {
            [NSApplication sharedApplication];
            unsigned long long seed;
            arc4random_buf(&seed, sizeof(seed));
            atomic_store(&generation, seed ?: 1);
            center = [UNUserNotificationCenter currentNotificationCenter];
            delegate = [ZingAloNotificationDelegate new];
            center.delegate = delegate;
            actions = [NSMutableArray new];
            // Old process/account callbacks cannot open a different account on restart.
            [center removeAllPendingNotificationRequests];
            [center removeAllDeliveredNotifications];
            refresh_settings();
        } @catch (NSException *exception) {
            (void)exception;
            atomic_store(&permission, -1);
        }
    });
}

void zalo_notifications_secure_umask(void) { umask(077); }
int zalo_notifications_permission(void) {
    if (![NSBundle mainBundle].bundleIdentifier.length) return -1;
    return atomic_load(&permission);
}
int zalo_notifications_error(void) { return atomic_load(&lastError); }
void zalo_notifications_refresh(void) { on_main(^{ if (center) refresh_settings(); }); }
void zalo_notifications_request(void) {
    on_main(^{
        if (!center) return;
        [center requestAuthorizationWithOptions:(UNAuthorizationOptionAlert | UNAuthorizationOptionBadge | UNAuthorizationOptionSound)
                            completionHandler:^(BOOL granted, NSError *error) {
            (void)granted;
            atomic_store(&lastError, (int)error.code);
            refresh_settings();
        }];
    });
}

int zalo_notifications_send(const char *json) {
    if (!json || atomic_load(&permission) != 3) return 0;
    NSData *data = [[NSString stringWithUTF8String:json] dataUsingEncoding:NSUTF8StringEncoding];
    NSDictionary *input = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if (![input isKindOfClass:[NSDictionary class]]) return 0;
    unsigned long long requested_generation = atomic_load(&generation);
    on_main(^{
        if (!center || atomic_load(&permission) != 3 || requested_generation != atomic_load(&generation)) {
            NSString *receipt = input[@"receipt"];
            if ([receipt isKindOfClass:[NSString class]] && receipt.length) zingalo_notification_receipt(receipt.UTF8String, -1);
            return;
        }
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = input[@"title"] ?: @"ZingAlo";
        content.body = input[@"body"] ?: @"";
        content.threadIdentifier = input[@"group"] ?: @"general";
        content.userInfo = @{@"generation": @(requested_generation), @"route": input[@"route"] ?: @"show"};
        // AudioEngine plays the configured tone once per coalesced batch.
        content.sound = nil;
        NSString *path = input[@"image"];
        if ([path isKindOfClass:[NSString class]] && path.length) {
            NSError *attachmentError;
            UNNotificationAttachment *attachment = [UNNotificationAttachment attachmentWithIdentifier:@"preview"
                URL:[NSURL fileURLWithPath:path] options:nil error:&attachmentError];
            if (attachment) content.attachments = @[attachment];
        }
        NSString *identifier = [NSString stringWithFormat:@"%llu:%@", requested_generation,
            input[@"identifier"] ?: content.threadIdentifier];
        UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:identifier content:content trigger:nil];
        [center addNotificationRequest:request withCompletionHandler:^(NSError *error) {
            atomic_store(&lastError, (int)error.code);
            if (requested_generation != atomic_load(&generation)) {
                [center removePendingNotificationRequestsWithIdentifiers:@[identifier]];
                [center removeDeliveredNotificationsWithIdentifiers:@[identifier]];
            }
            if (!error) atomic_fetch_add(&delivered, 1);
            NSString *receipt = input[@"receipt"];
            if ([receipt isKindOfClass:[NSString class]] && receipt.length) {
                zingalo_notification_receipt(receipt.UTF8String, (int)error.code);
            }
        }];
    });
    return 1;
}

void zalo_notifications_clear_group(const char *group) {
    if (!group) return;
    NSString *key = [NSString stringWithUTF8String:group];
    on_main(^{
        [center getDeliveredNotificationsWithCompletionHandler:^(NSArray<UNNotification *> *items) {
            NSMutableArray *ids = [NSMutableArray new];
            for (UNNotification *item in items) {
                if ([item.request.content.threadIdentifier isEqual:key]) [ids addObject:item.request.identifier];
            }
            [center removeDeliveredNotificationsWithIdentifiers:ids];
        }];
        [center getPendingNotificationRequestsWithCompletionHandler:^(NSArray<UNNotificationRequest *> *items) {
            NSMutableArray *ids = [NSMutableArray new];
            for (UNNotificationRequest *item in items) {
                if ([item.content.threadIdentifier isEqual:key]) [ids addObject:item.identifier];
            }
            [center removePendingNotificationRequestsWithIdentifiers:ids];
        }];
    });
}
void zalo_notifications_clear_all(void) {
    atomic_fetch_add(&generation, 1);
    on_main(^{
        [actions removeAllObjects];
        [center removeAllPendingNotificationRequests];
        [center removeAllDeliveredNotifications];
    });
}
void zalo_notifications_badge(int count) {
    on_main(^{
        atomic_store(&badge, MAX(0, count));
        [NSApp dockTile].badgeLabel = count > 0 ? (count > 99 ? @"99+" : [NSString stringWithFormat:@"%d", count]) : nil;
    });
}
// Called by the egui main thread. Ownership passes to Rust.
char *zalo_notifications_take_action(void) {
    if (![NSThread isMainThread] || !actions.count) return NULL;
    NSString *route = actions.firstObject;
    [actions removeObjectAtIndex:0];
    return strdup(route.UTF8String);
}
void zalo_notifications_free(char *value) { free(value); }

// Local probe: runs Cocoa without logging in or opening account data.
void zalo_notifications_pump(int milliseconds) {
    NSDate *end = [NSDate dateWithTimeIntervalSinceNow:milliseconds / 1000.0];
    while (end.timeIntervalSinceNow > 0) {
        @autoreleasepool {
            [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
        }
    }
    [center getDeliveredNotificationsWithCompletionHandler:^(NSArray<UNNotification *> *items) {
        atomic_store(&listed, (unsigned int)items.count);
    }];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.2]];
}
unsigned int zalo_notifications_stat(int which) {
    switch (which) {
        case 0: return atomic_load(&delivered);
        case 1: return atomic_load(&presented);
        case 2: return atomic_load(&activated);
        case 3: return atomic_load(&listed);
        case 4: return (unsigned int)atomic_load(&badge);
        default: return 0;
    }
}
