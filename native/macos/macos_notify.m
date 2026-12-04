#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <QuartzCore/QuartzCore.h>
#import <UserNotifications/UserNotifications.h>
#import <objc/runtime.h>
#include <math.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static BOOL ctdozlite_has_app_bundle(void) {
    NSBundle *main = [NSBundle mainBundle];
    NSString *bid = main.bundleIdentifier;
    if (bid == nil || bid.length == 0) {
        return NO;
    }
    NSString *ext = main.bundleURL.pathExtension;
    return ext != nil && [ext caseInsensitiveCompare:@"app"] == NSOrderedSame;
}

@interface CtdozNotificationDelegate : NSObject <UNUserNotificationCenterDelegate>
@end

@implementation CtdozNotificationDelegate

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions options))completionHandler {
    (void)center;
    UNNotificationPresentationOptions opts =
        UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList;
    if (notification.request.content.sound != nil) {
        opts |= UNNotificationPresentationOptionSound;
    }
    completionHandler(opts);
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))completionHandler {
    (void)center;
    (void)response;
    dispatch_async(dispatch_get_main_queue(), ^{
        NSApplication *app = [NSApplication sharedApplication];
        [app unhide:nil];
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        [app activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
        for (NSWindow *win in [app windows]) {
            if ([win isMiniaturized]) {
                [win deminiaturize:nil];
            }
            if ([win canBecomeKeyWindow]) {
                [win makeKeyAndOrderFront:nil];
            }
        }
    });
    completionHandler();
}

@end

static CtdozNotificationDelegate *g_delegate = nil;

static UNUserNotificationCenter *ctdozlite_ensure_center(void) {
    if (!ctdozlite_has_app_bundle()) {
        return nil;
    }
    @try {
        UNUserNotificationCenter *center = [UNUserNotificationCenter currentNotificationCenter];
        static dispatch_once_t onceToken;
        dispatch_once(&onceToken, ^{
            g_delegate = [[CtdozNotificationDelegate alloc] init];
            center.delegate = g_delegate;
        });
        return center;
    } @catch (NSException *ex) {
        (void)ex;
        return nil;
    }
}

void ctdozlite_macos_notify_setup(int request_if_undetermined) {
    @autoreleasepool {
        UNUserNotificationCenter *center = ctdozlite_ensure_center();
        if (center == nil || !request_if_undetermined) {
            return;
        }
        [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
            if (settings.authorizationStatus == UNAuthorizationStatusNotDetermined) {
                UNAuthorizationOptions opts =
                    UNAuthorizationOptionAlert | UNAuthorizationOptionSound | UNAuthorizationOptionBadge;
                [center requestAuthorizationWithOptions:opts completionHandler:^(BOOL granted, NSError *error) {
                    (void)granted;
                    (void)error;
                }];
            }
        }];
    }
}

static void ctdozlite_post_request(UNUserNotificationCenter *center,
                                   NSString *title,
                                   NSString *body,
                                   NSString *soundName) {
    UNMutableNotificationContent *content = [[UNMutableNotificationContent alloc] init];
    content.title = title ?: @"";
    content.body = body ?: @"";
    if (soundName != nil && soundName.length > 0) {
        content.sound = [UNNotificationSound defaultSound];
    }
    NSString *ident = [[NSUUID UUID] UUIDString];
    UNNotificationRequest *req =
        [UNNotificationRequest requestWithIdentifier:ident content:content trigger:nil];
    [center addNotificationRequest:req withCompletionHandler:^(NSError *error) {
        (void)error;
    }];
}

int ctdozlite_macos_notify(const char *title_utf8,
                           const char *body_utf8,
                           const char *sound_utf8) {
    @autoreleasepool {
        UNUserNotificationCenter *center = ctdozlite_ensure_center();
        if (center == nil) {
            return 0;
        }
        NSString *title = title_utf8 ? [NSString stringWithUTF8String:title_utf8] : @"";
        NSString *body = body_utf8 ? [NSString stringWithUTF8String:body_utf8] : @"";
        NSString *sound = (sound_utf8 && sound_utf8[0] != '\0')
                              ? [NSString stringWithUTF8String:sound_utf8]
                              : nil;
        [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
            UNAuthorizationStatus status = settings.authorizationStatus;
            if (status == UNAuthorizationStatusAuthorized ||
                status == UNAuthorizationStatusProvisional) {
                ctdozlite_post_request(center, title, body, sound);
            } else if (status == UNAuthorizationStatusNotDetermined) {
                UNAuthorizationOptions opts =
                    UNAuthorizationOptionAlert | UNAuthorizationOptionSound | UNAuthorizationOptionBadge;
                [center requestAuthorizationWithOptions:opts completionHandler:^(BOOL granted, NSError *error) {
                    (void)error;
                    if (granted) {
                        ctdozlite_post_request(center, title, body, sound);
                    }
                }];
            }
        }];
        return 1;
    }
}

static BOOL ctdozlite_reopen_handler(id self, SEL _cmd, NSApplication *sender, BOOL flag) {
    (void)self;
    (void)_cmd;
    (void)flag;
    for (NSWindow *win in [sender windows]) {
        NSString *title = [win title];
        if (title != nil &&
            ([title isEqualToString:@"ctdozlite"] ||
             ([title hasPrefix:@"("] && [title hasSuffix:@") ctdozlite"]))) {
            if ([win isMiniaturized]) {
                [win deminiaturize:nil];
            }
            [win makeKeyAndOrderFront:nil];
            break;
        }
    }
    [sender unhide:nil];
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [sender activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
    return YES;
}

void ctdozlite_macos_set_appearance(void *win_ptr, void *view_ptr, int dark_mode) {
    @autoreleasepool {
        NSAppearanceName name = dark_mode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua;
        NSAppearance *appearance = [NSAppearance appearanceNamed:name];
        if (appearance == nil) {
            return;
        }
        if (win_ptr != NULL) {
            NSWindow *win = (__bridge NSWindow *)win_ptr;
            [win setAppearance:appearance];
        }
        if (view_ptr != NULL) {
            NSView *view = (__bridge NSView *)view_ptr;
            [view setAppearance:appearance];
        }
    }
}

static _Atomic int64_t g_macos_paste_ms = 0;
static _Atomic int g_macos_system_dark = -1;
static void (*g_macos_theme_cb)(void) = NULL;
static id g_macos_paste_monitor = nil;
static id g_macos_theme_observer = nil;

void ctdozlite_macos_set_theme_callback(void (*cb)(void)) {
    g_macos_theme_cb = cb;
}

static int ctdozlite_read_system_dark_mode(void) {
    CFPreferencesAppSynchronize(kCFPreferencesAnyApplication);
    CFPropertyListRef val = CFPreferencesCopyAppValue(
        CFSTR("AppleInterfaceStyle"),
        kCFPreferencesAnyApplication
    );
    int is_dark = 0;
    if (val != NULL) {
        if (CFGetTypeID(val) == CFStringGetTypeID()) {
            is_dark = (CFStringCompare(
                (CFStringRef)val,
                CFSTR("Dark"),
                kCFCompareCaseInsensitive
            ) == kCFCompareEqualTo) ? 1 : 0;
        }
        CFRelease(val);
    }
    return is_dark;
}

int ctdozlite_macos_is_system_dark_mode(void) {
    int cached = atomic_load(&g_macos_system_dark);
    if (cached < 0) {
        cached = ctdozlite_read_system_dark_mode();
        atomic_store(&g_macos_system_dark, cached);
    }
    return cached;
}

static int64_t ctdozlite_uptime_ms(void) {
    return (int64_t)([[NSProcessInfo processInfo] systemUptime] * 1000.0);
}

void ctdozlite_macos_install_reopen_handler(void) {
    @autoreleasepool {
        static dispatch_once_t onceToken;
        dispatch_once(&onceToken, ^{
            atomic_store(&g_macos_system_dark, ctdozlite_read_system_dark_mode());
            g_macos_theme_observer = [[NSDistributedNotificationCenter defaultCenter]
                addObserverForName:@"AppleInterfaceStyleChangedNotification"
                            object:nil
                             queue:[NSOperationQueue mainQueue]
                        usingBlock:^(__unused NSNotification *note) {
                atomic_store(&g_macos_system_dark, ctdozlite_read_system_dark_mode());
                if (g_macos_theme_cb != NULL) {
                    g_macos_theme_cb();
                }
            }];
            id delegate = [[NSApplication sharedApplication] delegate];
            if (delegate != nil) {
                Class cls = object_getClass(delegate);
                SEL sel = @selector(applicationShouldHandleReopen:hasVisibleWindows:);
                if (!class_respondsToSelector(cls, sel)) {
                    NSString *enc = [NSString stringWithFormat:@"%s@:@%s", @encode(BOOL), @encode(BOOL)];
                    class_addMethod(cls, sel, (IMP)ctdozlite_reopen_handler, [enc UTF8String]);
                }
            }
            g_macos_paste_monitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown
                                                                          handler:^NSEvent *(NSEvent *event) {
                NSEventModifierFlags flags =
                    [event modifierFlags] & NSEventModifierFlagDeviceIndependentFlagsMask;
                BOOL is_cmd_only = (flags & NSEventModifierFlagCommand) != 0 &&
                                   (flags & (NSEventModifierFlagControl | NSEventModifierFlagOption)) == 0;
                if (is_cmd_only && ![event isARepeat]) {
                    NSString *chars = [event charactersIgnoringModifiers];
                    if ([event keyCode] == 9 ||
                        (chars != nil && [chars caseInsensitiveCompare:@"v"] == NSOrderedSame)) {
                        atomic_store(&g_macos_paste_ms, ctdozlite_uptime_ms());
                    }
                }
                return event;
            }];
        });
    }
}

int ctdozlite_macos_take_paste_triggered(void) {
    int64_t ts = atomic_exchange(&g_macos_paste_ms, 0);
    if (ts <= 0) {
        return 0;
    }
    int64_t delta = ctdozlite_uptime_ms() - ts;
    return (delta >= 0 && delta <= 300) ? 1 : 0;
}

static NSData *ctdozlite_nsimage_to_png(NSImage *img) {
    if (img == nil) {
        return nil;
    }
    CGImageRef cg = [img CGImageForProposedRect:NULL context:nil hints:nil];
    if (cg != NULL) {
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:cg];
        if (rep != nil) {
            return [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        }
    }
    NSData *tiff = [img TIFFRepresentation];
    if (tiff != nil && tiff.length > 0) {
        NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:tiff];
        if (rep != nil) {
            return [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        }
    }
    return nil;
}

uint8_t *ctdozlite_macos_clipboard_image_png(size_t *out_len) {
    if (out_len == NULL) {
        return NULL;
    }
    *out_len = 0;
    @autoreleasepool {
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        if (pb == nil) {
            return NULL;
        }
        NSData *pngData = [pb dataForType:NSPasteboardTypePNG];
        if (pngData == nil || pngData.length <= 8) {
            NSArray<NSPasteboardType> *directTypes = @[
                @"public.jpeg",
                @"public.heic",
                @"org.webmproject.webp",
                @"com.compuserve.gif",
            ];
            for (NSPasteboardType t in directTypes) {
                NSData *raw = [pb dataForType:t];
                if (raw != nil && raw.length > 8) {
                    NSImage *img = [[NSImage alloc] initWithData:raw];
                    pngData = ctdozlite_nsimage_to_png(img);
                    if (pngData != nil && pngData.length > 8) {
                        break;
                    }
                }
            }
        }
        if (pngData == nil || pngData.length <= 8) {
            BOOL hasRtfAndText = ([pb dataForType:NSPasteboardTypeRTF] != nil) &&
                                 ([pb dataForType:NSPasteboardTypeString] != nil);
            if (!hasRtfAndText) {
                NSData *tiff = [pb dataForType:NSPasteboardTypeTIFF];
                if (tiff != nil && tiff.length > 8) {
                    NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:tiff];
                    if (rep != nil) {
                        pngData = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
                    }
                    if (pngData == nil || pngData.length <= 8) {
                        NSImage *img = [[NSImage alloc] initWithData:tiff];
                        pngData = ctdozlite_nsimage_to_png(img);
                    }
                }
            }
        }
        if ((pngData == nil || pngData.length <= 8) && [pb dataForType:NSPasteboardTypeString] == nil) {
            if ([pb canReadObjectForClasses:@[[NSImage class]] options:nil]) {
                NSImage *img = [[NSImage alloc] initWithPasteboard:pb];
                pngData = ctdozlite_nsimage_to_png(img);
            }
        }
        if (pngData == nil || pngData.length <= 8) {
            return NULL;
        }
        uint8_t *buf = (uint8_t *)malloc(pngData.length);
        if (buf == NULL) {
            return NULL;
        }
        memcpy(buf, pngData.bytes, pngData.length);
        *out_len = pngData.length;
        return buf;
    }
}

char *ctdozlite_macos_clipboard_file_paths(void) {
    @autoreleasepool {
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        if (pb == nil) {
            return NULL;
        }
        NSDictionary *opts = @{ NSPasteboardURLReadingFileURLsOnlyKey: @YES };
        NSArray *urls = [pb readObjectsForClasses:@[[NSURL class]] options:opts];
        if (urls == nil || urls.count == 0) {
            return NULL;
        }
        NSMutableArray<NSString *> *paths = [NSMutableArray arrayWithCapacity:urls.count];
        for (id obj in urls) {
            if ([obj isKindOfClass:[NSURL class]]) {
                NSURL *u = (NSURL *)obj;
                if ([u isFileURL] && u.path.length > 0) {
                    [paths addObject:u.path];
                }
            }
        }
        if (paths.count == 0) {
            return NULL;
        }
        NSString *joined = [paths componentsJoinedByString:@"\n"];
        const char *utf8 = [joined UTF8String];
        return utf8 != NULL ? strdup(utf8) : NULL;
    }
}

void ctdozlite_macos_free_buf(void *ptr) {
    free(ptr);
}

@interface CtdozFlippedView : NSView
@end

@implementation CtdozFlippedView
- (BOOL)isFlipped {
    return YES;
}
@end

@interface CtdozClickableView : CtdozFlippedView
@property (nonatomic, copy) void (^onClick)(void);
@end

@implementation CtdozClickableView
- (void)mouseUp:(NSEvent *)event {
    NSPoint pt = [self convertPoint:event.locationInWindow fromView:nil];
    if (NSPointInRect(pt, self.bounds) && self.onClick != nil) {
        self.onClick();
    }
}
@end

@interface CtdozCornerPopupPanel : NSPanel
@property (nonatomic, copy) void (^onEscape)(void);
@end

@implementation CtdozCornerPopupPanel
- (BOOL)canBecomeKeyWindow {
    return YES;
}
- (BOOL)canBecomeMainWindow {
    return NO;
}
- (void)cancelOperation:(id)sender {
    (void)sender;
    if (self.onEscape != nil) {
        self.onEscape();
    }
}
@end

@interface CtdozCornerPopupController : NSObject <NSTextFieldDelegate>
@property (nonatomic, strong) CtdozCornerPopupPanel *panel;
@property (nonatomic, strong) NSVisualEffectView *effectView;
@property (nonatomic, strong) CtdozFlippedView *contentRoot;
@property (nonatomic, strong) NSImageView *logoView;
@property (nonatomic, strong) NSTextField *headerLabel;
@property (nonatomic, strong) NSView *unreadPill;
@property (nonatomic, strong) NSTextField *unreadLabel;
@property (nonatomic, strong) NSButton *openBtn;
@property (nonatomic, strong) NSButton *closeBtn;
@property (nonatomic, strong) CtdozClickableView *bodyArea;
@property (nonatomic, strong) NSImageView *avatarImageView;
@property (nonatomic, strong) NSView *avatarFallbackView;
@property (nonatomic, strong) NSTextField *avatarInitialLabel;
@property (nonatomic, strong) NSView *groupDotView;
@property (nonatomic, strong) NSTextField *senderLabel;
@property (nonatomic, strong) NSTextField *previewLabel;
@property (nonatomic, strong) NSTextField *replyField;
@property (nonatomic, strong) NSButton *sendBtn;
@property (nonatomic, strong) NSView *progressBar;
@property (nonatomic, strong) NSTimer *countdownTimer;
@property (nonatomic, copy) NSString *currentThreadId;
@property (nonatomic, assign) int currentIsGroup;
@property (nonatomic, assign) double remainingSecs;
@property (nonatomic, assign) int pendingAction;
@property (nonatomic, copy) NSString *pendingThreadId;
@property (nonatomic, assign) int pendingIsGroup;
@property (nonatomic, copy) NSString *pendingReplyText;
@end

static CtdozCornerPopupController *g_corner_popup = nil;
static const CGFloat kPopupW = 376.0;
static const CGFloat kPopupH = 158.0;
static const double kPopupDurationSecs = 8.0;

static NSColor *ctdozlite_avatar_color_for(NSString *name) {
    NSUInteger h = 5381;
    const char *s = [name UTF8String];
    if (s != NULL) {
        while (*s) {
            h = ((h << 5) + h) + (unsigned char)(*s++);
        }
    }
    NSArray<NSColor *> *palette = @[
        [NSColor colorWithSRGBRed:0.15 green:0.47 blue:0.93 alpha:1.0],
        [NSColor colorWithSRGBRed:0.61 green:0.35 blue:0.71 alpha:1.0],
        [NSColor colorWithSRGBRed:0.09 green:0.63 blue:0.52 alpha:1.0],
        [NSColor colorWithSRGBRed:0.90 green:0.49 blue:0.13 alpha:1.0],
        [NSColor colorWithSRGBRed:0.84 green:0.27 blue:0.36 alpha:1.0],
        [NSColor colorWithSRGBRed:0.25 green:0.55 blue:0.82 alpha:1.0],
    ];
    return palette[h % palette.count];
}

static NSTextField *ctdozlite_make_label(NSRect frame, NSFont *font, NSColor *color) {
    NSTextField *tf = [[NSTextField alloc] initWithFrame:frame];
    tf.editable = NO;
    tf.selectable = NO;
    tf.bordered = NO;
    tf.drawsBackground = NO;
    tf.font = font;
    tf.textColor = color;
    tf.lineBreakMode = NSLineBreakByTruncatingTail;
    return tf;
}

@implementation CtdozCornerPopupController

- (instancetype)init {
    self = [super init];
    if (self == nil) {
        return nil;
    }
    NSRect frame = NSMakeRect(0, 0, kPopupW, kPopupH);
    self.panel = [[CtdozCornerPopupPanel alloc]
        initWithContentRect:frame
                  styleMask:(NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel)
                    backing:NSBackingStoreBuffered
                      defer:NO];
    self.panel.level = NSFloatingWindowLevel;
    self.panel.collectionBehavior =
        NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorTransient |
        NSWindowCollectionBehaviorFullScreenAuxiliary;
    self.panel.opaque = NO;
    self.panel.backgroundColor = [NSColor clearColor];
    self.panel.hasShadow = YES;
    self.panel.hidesOnDeactivate = NO;
    self.panel.releasedWhenClosed = NO;

    __weak typeof(self) weakSelf = self;
    self.panel.onEscape = ^{
        [weakSelf handleDismiss:nil];
    };

    self.effectView = [[NSVisualEffectView alloc] initWithFrame:frame];
    self.effectView.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    self.effectView.state = NSVisualEffectStateActive;
    self.effectView.wantsLayer = YES;
    self.effectView.layer.cornerRadius = 16.0;
    self.effectView.layer.masksToBounds = YES;
    self.effectView.layer.borderWidth = 1.0;

    self.contentRoot = [[CtdozFlippedView alloc] initWithFrame:frame];
    [self.effectView addSubview:self.contentRoot];

    self.logoView = [[NSImageView alloc] initWithFrame:NSMakeRect(14, 12, 16, 16)];
    self.logoView.imageScaling = NSImageScaleProportionallyUpOrDown;
    self.logoView.image = [[NSApplication sharedApplication] applicationIconImage];
    self.logoView.wantsLayer = YES;
    self.logoView.layer.cornerRadius = 4.0;
    self.logoView.layer.masksToBounds = YES;
    [self.contentRoot addSubview:self.logoView];

    self.headerLabel = ctdozlite_make_label(
        NSMakeRect(36, 12, 152, 16),
        [NSFont systemFontOfSize:11.5 weight:NSFontWeightSemibold],
        [NSColor secondaryLabelColor]
    );
    self.headerLabel.stringValue = @"ctdozlite · Tin nhắn mới";
    [self.contentRoot addSubview:self.headerLabel];

    self.unreadPill = [[CtdozFlippedView alloc] initWithFrame:NSMakeRect(184, 11, 74, 18)];
    self.unreadPill.wantsLayer = YES;
    self.unreadPill.layer.cornerRadius = 9.0;
    self.unreadPill.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.0 green:0.408 blue:1.0 alpha:1.0].CGColor;
    self.unreadLabel = ctdozlite_make_label(
        NSMakeRect(6, 2, 62, 14),
        [NSFont systemFontOfSize:10.5 weight:NSFontWeightSemibold],
        [NSColor whiteColor]
    );
    self.unreadLabel.alignment = NSTextAlignmentCenter;
    [self.unreadPill addSubview:self.unreadLabel];
    [self.contentRoot addSubview:self.unreadPill];

    self.openBtn = [[NSButton alloc] initWithFrame:NSMakeRect(276, 9, 64, 22)];
    self.openBtn.bordered = NO;
    self.openBtn.title = @"Mở chat";
    self.openBtn.font = [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold];
    self.openBtn.wantsLayer = YES;
    self.openBtn.layer.cornerRadius = 7.0;
    self.openBtn.target = self;
    self.openBtn.action = @selector(handleOpenChat:);
    [self.contentRoot addSubview:self.openBtn];

    self.closeBtn = [[NSButton alloc] initWithFrame:NSMakeRect(344, 9, 22, 22)];
    self.closeBtn.bordered = NO;
    self.closeBtn.title = @"✕";
    self.closeBtn.font = [NSFont systemFontOfSize:12.0 weight:NSFontWeightMedium];
    self.closeBtn.target = self;
    self.closeBtn.action = @selector(handleDismiss:);
    [self.contentRoot addSubview:self.closeBtn];

    self.bodyArea = [[CtdozClickableView alloc] initWithFrame:NSMakeRect(14, 38, kPopupW - 28, 60)];
    self.bodyArea.onClick = ^{
        [weakSelf handleOpenChat:nil];
    };
    [self.contentRoot addSubview:self.bodyArea];

    self.avatarFallbackView = [[CtdozFlippedView alloc] initWithFrame:NSMakeRect(0, 6, 44, 44)];
    self.avatarFallbackView.wantsLayer = YES;
    self.avatarFallbackView.layer.cornerRadius = 22.0;
    self.avatarFallbackView.layer.masksToBounds = YES;
    self.avatarInitialLabel = ctdozlite_make_label(
        NSMakeRect(0, 11, 44, 22),
        [NSFont systemFontOfSize:17.0 weight:NSFontWeightSemibold],
        [NSColor whiteColor]
    );
    self.avatarInitialLabel.alignment = NSTextAlignmentCenter;
    [self.avatarFallbackView addSubview:self.avatarInitialLabel];
    [self.bodyArea addSubview:self.avatarFallbackView];

    self.avatarImageView = [[NSImageView alloc] initWithFrame:NSMakeRect(0, 6, 44, 44)];
    self.avatarImageView.imageScaling = NSImageScaleProportionallyUpOrDown;
    self.avatarImageView.wantsLayer = YES;
    self.avatarImageView.layer.cornerRadius = 22.0;
    self.avatarImageView.layer.masksToBounds = YES;
    self.avatarImageView.hidden = YES;
    [self.bodyArea addSubview:self.avatarImageView];

    self.groupDotView = [[NSView alloc] initWithFrame:NSMakeRect(32, 38, 12, 12)];
    self.groupDotView.wantsLayer = YES;
    self.groupDotView.layer.cornerRadius = 6.0;
    self.groupDotView.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.09 green:0.70 blue:0.42 alpha:1.0].CGColor;
    self.groupDotView.layer.borderWidth = 1.5;
    self.groupDotView.hidden = YES;
    [self.bodyArea addSubview:self.groupDotView];

    self.senderLabel = ctdozlite_make_label(
        NSMakeRect(56, 4, kPopupW - 28 - 56, 19),
        [NSFont systemFontOfSize:13.5 weight:NSFontWeightSemibold],
        [NSColor labelColor]
    );
    [self.bodyArea addSubview:self.senderLabel];

    self.previewLabel = ctdozlite_make_label(
        NSMakeRect(56, 25, kPopupW - 28 - 56, 34),
        [NSFont systemFontOfSize:12.5 weight:NSFontWeightRegular],
        [NSColor secondaryLabelColor]
    );
    self.previewLabel.usesSingleLineMode = NO;
    self.previewLabel.maximumNumberOfLines = 2;
    self.previewLabel.lineBreakMode = NSLineBreakByWordWrapping;
    self.previewLabel.cell.truncatesLastVisibleLine = YES;
    [self.bodyArea addSubview:self.previewLabel];

    self.replyField = [[NSTextField alloc] initWithFrame:NSMakeRect(14, 108, 300, 30)];
    self.replyField.font = [NSFont systemFontOfSize:12.5 weight:NSFontWeightRegular];
    self.replyField.placeholderString = @"Trả lời nhanh…";
    self.replyField.bezeled = YES;
    self.replyField.bezelStyle = NSTextFieldRoundedBezel;
    self.replyField.focusRingType = NSFocusRingTypeNone;
    self.replyField.delegate = self;
    [self.contentRoot addSubview:self.replyField];

    self.sendBtn = [[NSButton alloc] initWithFrame:NSMakeRect(322, 108, 40, 30)];
    self.sendBtn.bordered = NO;
    self.sendBtn.title = @"Gửi";
    self.sendBtn.font = [NSFont systemFontOfSize:12.0 weight:NSFontWeightSemibold];
    self.sendBtn.wantsLayer = YES;
    self.sendBtn.layer.cornerRadius = 8.0;
    self.sendBtn.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.0 green:0.408 blue:1.0 alpha:1.0].CGColor;
    self.sendBtn.contentTintColor = [NSColor whiteColor];
    self.sendBtn.target = self;
    self.sendBtn.action = @selector(handleSendReply:);
    [self.contentRoot addSubview:self.sendBtn];

    self.progressBar = [[NSView alloc] initWithFrame:NSMakeRect(14, 148, kPopupW - 28, 3)];
    self.progressBar.wantsLayer = YES;
    self.progressBar.layer.cornerRadius = 1.5;
    self.progressBar.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.0 green:0.408 blue:1.0 alpha:1.0].CGColor;
    [self.contentRoot addSubview:self.progressBar];

    self.panel.contentView = self.effectView;
    return self;
}

- (void)applyThemeDark:(BOOL)darkMode {
    NSAppearance *appearance = [NSAppearance appearanceNamed:(darkMode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua)];
    self.panel.appearance = appearance;
    self.effectView.appearance = appearance;
    self.effectView.material = darkMode ? NSVisualEffectMaterialHUDWindow : NSVisualEffectMaterialPopover;
    self.effectView.layer.borderColor = darkMode
        ? [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.14].CGColor
        : [NSColor colorWithSRGBRed:0.06 green:0.09 blue:0.16 alpha:0.14].CGColor;
    self.openBtn.layer.backgroundColor = darkMode
        ? [NSColor colorWithSRGBRed:0.23 green:0.51 blue:0.96 alpha:0.22].CGColor
        : [NSColor colorWithSRGBRed:0.0 green:0.408 blue:1.0 alpha:0.10].CGColor;
    self.openBtn.contentTintColor = darkMode
        ? [NSColor colorWithSRGBRed:0.58 green:0.77 blue:1.0 alpha:1.0]
        : [NSColor colorWithSRGBRed:0.0 green:0.408 blue:1.0 alpha:1.0];
    self.closeBtn.contentTintColor = [NSColor secondaryLabelColor];
    self.groupDotView.layer.borderColor = darkMode
        ? [NSColor colorWithSRGBRed:0.12 green:0.16 blue:0.22 alpha:1.0].CGColor
        : [NSColor whiteColor].CGColor;
    NSMutableAttributedString *sendTitle = [[NSMutableAttributedString alloc]
        initWithString:@"Gửi"
            attributes:@{
                NSFontAttributeName: [NSFont systemFontOfSize:12.0 weight:NSFontWeightSemibold],
                NSForegroundColorAttributeName: [NSColor whiteColor],
            }];
    self.sendBtn.attributedTitle = sendTitle;
    NSMutableAttributedString *openTitle = [[NSMutableAttributedString alloc]
        initWithString:@"Mở chat"
            attributes:@{
                NSFontAttributeName: [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold],
                NSForegroundColorAttributeName: self.openBtn.contentTintColor,
            }];
    self.openBtn.attributedTitle = openTitle;
}

- (void)positionBottomRight {
    NSScreen *screen = [NSScreen mainScreen];
    if (screen == nil) {
        NSArray<NSScreen *> *screens = [NSScreen screens];
        if (screens.count > 0) {
            screen = screens.firstObject;
        }
    }
    if (screen == nil) {
        return;
    }
    NSRect vf = screen.visibleFrame;
    CGFloat x = NSMaxX(vf) - kPopupW - 16.0;
    CGFloat y = NSMinY(vf) + 16.0;
    [self.panel setFrameOrigin:NSMakePoint(x, y)];
}

- (void)showWithThreadId:(NSString *)threadId
                  sender:(NSString *)sender
                 preview:(NSString *)preview
              avatarPath:(NSString *)avatarPath
                 isGroup:(int)isGroup
             unreadTotal:(int)unreadTotal
                darkMode:(BOOL)darkMode {
    self.currentThreadId = threadId ?: @"";
    self.currentIsGroup = isGroup;
    self.pendingAction = 0;
    self.pendingThreadId = nil;
    self.pendingReplyText = nil;
    self.remainingSecs = kPopupDurationSecs;

    [self applyThemeDark:darkMode];
    [self positionBottomRight];

    self.senderLabel.stringValue = sender.length > 0 ? sender : @"Tin nhắn mới";
    self.previewLabel.stringValue = preview.length > 0 ? preview : @"";
    self.replyField.stringValue = @"";

    if (unreadTotal > 1) {
        NSString *badge = [NSString stringWithFormat:@"%d chưa đọc", unreadTotal];
        self.unreadLabel.stringValue = badge;
        CGFloat bw = MAX(68.0, [badge sizeWithAttributes:@{NSFontAttributeName: self.unreadLabel.font}].width + 16.0);
        self.unreadPill.frame = NSMakeRect(184, 11, MIN(bw, 86.0), 18);
        self.unreadLabel.frame = NSMakeRect(4, 2, self.unreadPill.frame.size.width - 8.0, 14);
        self.unreadPill.hidden = NO;
    } else {
        self.unreadPill.hidden = YES;
    }

    NSImage *avImg = nil;
    if (avatarPath.length > 0 && [[NSFileManager defaultManager] fileExistsAtPath:avatarPath]) {
        avImg = [[NSImage alloc] initWithContentsOfFile:avatarPath];
    }
    if (avImg != nil) {
        self.avatarImageView.image = avImg;
        self.avatarImageView.hidden = NO;
        self.avatarFallbackView.hidden = YES;
    } else {
        self.avatarImageView.hidden = YES;
        self.avatarFallbackView.hidden = NO;
        self.avatarFallbackView.layer.backgroundColor = ctdozlite_avatar_color_for(self.senderLabel.stringValue).CGColor;
        NSString *initial = @"?";
        if (self.senderLabel.stringValue.length > 0) {
            NSRange r = [self.senderLabel.stringValue rangeOfComposedCharacterSequenceAtIndex:0];
            initial = [[self.senderLabel.stringValue substringWithRange:r] uppercaseString];
        }
        self.avatarInitialLabel.stringValue = initial;
    }
    self.groupDotView.hidden = (isGroup == 0);
    self.progressBar.frame = NSMakeRect(14, 148, kPopupW - 28, 3);

    [self.panel orderFrontRegardless];

    [self.countdownTimer invalidate];
    __weak typeof(self) weakSelf = self;
    self.countdownTimer = [NSTimer scheduledTimerWithTimeInterval:0.05
                                                          repeats:YES
                                                            block:^(__unused NSTimer *t) {
        [weakSelf onTick];
    }];
}

- (void)hidePanel {
    [self.countdownTimer invalidate];
    self.countdownTimer = nil;
    [self.panel orderOut:nil];
}

- (void)notifyRust {
    if (g_macos_theme_cb != NULL) {
        g_macos_theme_cb();
    }
}

- (void)onTick {
    if (!self.panel.isVisible) {
        [self.countdownTimer invalidate];
        self.countdownTimer = nil;
        return;
    }
    NSPoint mouse = [NSEvent mouseLocation];
    BOOL hovered = NSPointInRect(mouse, self.panel.frame);
    BOOL typing = self.replyField.stringValue.length > 0 || self.panel.isKeyWindow;
    if (hovered || typing) {
        self.remainingSecs = kPopupDurationSecs;
    } else {
        self.remainingSecs -= 0.05;
    }
    if (self.remainingSecs <= 0.0) {
        [self handleDismiss:nil];
        return;
    }
    CGFloat frac = (CGFloat)(self.remainingSecs / kPopupDurationSecs);
    if (frac < 0.0) frac = 0.0;
    if (frac > 1.0) frac = 1.0;
    self.progressBar.frame = NSMakeRect(14, 148, (kPopupW - 28) * frac, 3);
}

- (void)handleOpenChat:(id)sender {
    (void)sender;
    self.pendingAction = 1;
    self.pendingThreadId = self.currentThreadId ?: @"";
    self.pendingIsGroup = self.currentIsGroup;
    self.pendingReplyText = nil;
    [self hidePanel];
    NSApplication *app = [NSApplication sharedApplication];
    [app unhide:nil];
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [app activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
    for (NSWindow *win in [app windows]) {
        if (win != self.panel && [win canBecomeMainWindow]) {
            if ([win isMiniaturized]) {
                [win deminiaturize:nil];
            }
            [win makeKeyAndOrderFront:nil];
            break;
        }
    }
    [self notifyRust];
}

- (void)handleSendReply:(id)sender {
    (void)sender;
    NSString *trimmed = [self.replyField.stringValue
        stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (trimmed.length == 0) {
        return;
    }
    self.pendingAction = 2;
    self.pendingThreadId = self.currentThreadId ?: @"";
    self.pendingIsGroup = self.currentIsGroup;
    self.pendingReplyText = trimmed;
    self.replyField.stringValue = @"";
    [self hidePanel];
    [self notifyRust];
}

- (void)handleDismiss:(id)sender {
    (void)sender;
    self.pendingAction = 3;
    self.pendingThreadId = nil;
    self.pendingReplyText = nil;
    [self hidePanel];
    [self notifyRust];
}

- (BOOL)control:(NSControl *)control textView:(NSTextView *)textView doCommandBySelector:(SEL)commandSelector {
    (void)control;
    (void)textView;
    if (commandSelector == @selector(insertNewline:)) {
        [self handleSendReply:nil];
        return YES;
    }
    if (commandSelector == @selector(cancelOperation:)) {
        [self handleDismiss:nil];
        return YES;
    }
    return NO;
}

@end

void ctdozlite_macos_show_corner_popup(
    const char *thread_id_utf8,
    const char *sender_utf8,
    const char *preview_utf8,
    const char *avatar_path_utf8,
    int is_group,
    int unread_total,
    int dark_mode
) {
    @autoreleasepool {
        NSString *tid = thread_id_utf8 != NULL ? [NSString stringWithUTF8String:thread_id_utf8] : @"";
        NSString *sender = sender_utf8 != NULL ? [NSString stringWithUTF8String:sender_utf8] : @"";
        NSString *preview = preview_utf8 != NULL ? [NSString stringWithUTF8String:preview_utf8] : @"";
        NSString *avatar = avatar_path_utf8 != NULL ? [NSString stringWithUTF8String:avatar_path_utf8] : @"";
        if (g_corner_popup == nil) {
            g_corner_popup = [[CtdozCornerPopupController alloc] init];
        }
        [g_corner_popup showWithThreadId:tid
                                  sender:sender
                                 preview:preview
                              avatarPath:avatar
                                 isGroup:is_group
                             unreadTotal:unread_total
                                darkMode:(dark_mode != 0)];
    }
}

void ctdozlite_macos_hide_corner_popup(void) {
    @autoreleasepool {
        if (g_corner_popup != nil) {
            [g_corner_popup hidePanel];
        }
    }
}

int ctdozlite_macos_poll_corner_popup_action(
    char **out_thread_id,
    int *out_is_group,
    char **out_reply_text
) {
    @autoreleasepool {
        if (g_corner_popup == nil || g_corner_popup.pendingAction == 0) {
            return 0;
        }
        int act = g_corner_popup.pendingAction;
        g_corner_popup.pendingAction = 0;
        if (out_thread_id != NULL && g_corner_popup.pendingThreadId != nil) {
            const char *s = [g_corner_popup.pendingThreadId UTF8String];
            *out_thread_id = s != NULL ? strdup(s) : NULL;
        }
        if (out_is_group != NULL) {
            *out_is_group = g_corner_popup.pendingIsGroup;
        }
        if (out_reply_text != NULL && g_corner_popup.pendingReplyText != nil) {
            const char *r = [g_corner_popup.pendingReplyText UTF8String];
            *out_reply_text = r != NULL ? strdup(r) : NULL;
        }
        g_corner_popup.pendingThreadId = nil;
        g_corner_popup.pendingReplyText = nil;
        return act;
    }
}

typedef void (*ctdozlite_incoming_call_cb)(int action);
static ctdozlite_incoming_call_cb g_incoming_call_cb = NULL;
static _Atomic int g_incoming_call_pending_action = 0;

@interface CtdozIncomingCallController : NSObject
@property (nonatomic, strong) CtdozCornerPopupPanel *panel;
@property (nonatomic, strong) NSVisualEffectView *effectView;
@property (nonatomic, strong) CtdozFlippedView *contentRoot;
@property (nonatomic, strong) NSImageView *logoView;
@property (nonatomic, strong) NSTextField *headerLabel;
@property (nonatomic, strong) NSView *liveDot;
@property (nonatomic, strong) NSView *avatarRingView;
@property (nonatomic, strong) NSView *avatarFallbackView;
@property (nonatomic, strong) NSTextField *avatarInitialLabel;
@property (nonatomic, strong) NSImageView *avatarImageView;
@property (nonatomic, strong) NSTextField *callerLabel;
@property (nonatomic, strong) NSTextField *statusLabel;
@property (nonatomic, strong) NSButton *declineBtn;
@property (nonatomic, strong) NSButton *acceptCamOffBtn;
@property (nonatomic, strong) NSButton *acceptBtn;
@property (nonatomic, strong) NSButton *muteBtn;
@property (nonatomic, strong) NSButton *openAppBtn;
@property (nonatomic, strong) NSButton *hangupBtn;
@property (nonatomic, strong) NSSound *ringSound;
@property (nonatomic, strong) NSTimer *ringTimer;
@property (nonatomic, strong) NSTimer *ringEchoTimer;
@property (nonatomic, strong) NSTimer *pulseTimer;
@property (nonatomic, strong) NSTimer *autoDismissTimer;
@property (nonatomic, strong) NSTimer *durationTimer;
@property (nonatomic, strong) NSDate *connectedSince;
@property (nonatomic, copy) NSString *activeStatusPrefix;
@property (nonatomic, assign) double pulsePhase;
@property (nonatomic, assign) BOOL currentIsVideo;
@property (nonatomic, assign) BOOL currentIsGroup;
@property (nonatomic, assign) BOOL inActiveCallMode;
@property (nonatomic, assign) BOOL activeConnected;
@property (nonatomic, assign) BOOL activeMicMuted;
@property (nonatomic, assign) BOOL lastDarkMode;
@property (nonatomic, assign) uint64_t currentCallId;
@property (nonatomic, assign) uint64_t dismissedCallId;
@end

static CtdozIncomingCallController *g_incoming_call_panel = nil;
static const CGFloat kCallPopupW = 364.0;
static const CGFloat kCallPopupH = 138.0;

static NSAttributedString *ctdozlite_centered_btn_title(NSString *text, CGFloat size, NSColor *color) {
    NSMutableParagraphStyle *ps = [[NSMutableParagraphStyle alloc] init];
    ps.alignment = NSTextAlignmentCenter;
    return [[NSAttributedString alloc]
        initWithString:(text ?: @"")
            attributes:@{
                NSFontAttributeName: [NSFont systemFontOfSize:size weight:NSFontWeightSemibold],
                NSForegroundColorAttributeName: color,
                NSParagraphStyleAttributeName: ps,
            }];
}

@implementation CtdozIncomingCallController

- (instancetype)init {
    self = [super init];
    if (self == nil) {
        return nil;
    }
    NSRect frame = NSMakeRect(0, 0, kCallPopupW, kCallPopupH);
    self.panel = [[CtdozCornerPopupPanel alloc]
        initWithContentRect:frame
                  styleMask:(NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel)
                    backing:NSBackingStoreBuffered
                      defer:NO];
    self.panel.level = NSStatusWindowLevel;
    self.panel.collectionBehavior =
        NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorTransient |
        NSWindowCollectionBehaviorFullScreenAuxiliary;
    self.panel.opaque = NO;
    self.panel.backgroundColor = [NSColor clearColor];
    self.panel.hasShadow = YES;
    self.panel.hidesOnDeactivate = NO;
    self.panel.releasedWhenClosed = NO;
    self.panel.movableByWindowBackground = YES;

    __weak typeof(self) weakSelf = self;
    self.panel.onEscape = ^{
        if (weakSelf != nil && !weakSelf.inActiveCallMode) {
            [weakSelf handleDecline:nil];
        }
    };

    self.effectView = [[NSVisualEffectView alloc] initWithFrame:frame];
    self.effectView.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    self.effectView.state = NSVisualEffectStateActive;
    self.effectView.wantsLayer = YES;
    self.effectView.layer.cornerRadius = 16.0;
    self.effectView.layer.masksToBounds = YES;
    self.effectView.layer.borderWidth = 1.0;

    self.contentRoot = [[CtdozFlippedView alloc] initWithFrame:frame];
    [self.effectView addSubview:self.contentRoot];

    self.logoView = [[NSImageView alloc] initWithFrame:NSMakeRect(14, 12, 16, 16)];
    self.logoView.imageScaling = NSImageScaleProportionallyUpOrDown;
    self.logoView.image = [[NSApplication sharedApplication] applicationIconImage];
    self.logoView.wantsLayer = YES;
    self.logoView.layer.cornerRadius = 4.0;
    self.logoView.layer.masksToBounds = YES;
    [self.contentRoot addSubview:self.logoView];

    self.headerLabel = ctdozlite_make_label(
        NSMakeRect(36, 12, 290, 16),
        [NSFont systemFontOfSize:11.5 weight:NSFontWeightSemibold],
        [NSColor secondaryLabelColor]
    );
    self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi thoại đến";
    [self.contentRoot addSubview:self.headerLabel];

    self.liveDot = [[NSView alloc] initWithFrame:NSMakeRect(kCallPopupW - 24, 16, 8, 8)];
    self.liveDot.wantsLayer = YES;
    self.liveDot.layer.cornerRadius = 4.0;
    self.liveDot.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.11 green:0.73 blue:0.33 alpha:1.0].CGColor;
    [self.contentRoot addSubview:self.liveDot];

    self.avatarRingView = [[NSView alloc] initWithFrame:NSMakeRect(12, 36, 48, 48)];
    self.avatarRingView.wantsLayer = YES;
    self.avatarRingView.layer.cornerRadius = 24.0;
    self.avatarRingView.layer.borderWidth = 2.0;
    self.avatarRingView.layer.borderColor =
        [NSColor colorWithSRGBRed:0.11 green:0.73 blue:0.33 alpha:0.95].CGColor;
    [self.contentRoot addSubview:self.avatarRingView];

    self.avatarFallbackView = [[CtdozFlippedView alloc] initWithFrame:NSMakeRect(14, 38, 44, 44)];
    self.avatarFallbackView.wantsLayer = YES;
    self.avatarFallbackView.layer.cornerRadius = 22.0;
    self.avatarFallbackView.layer.masksToBounds = YES;
    self.avatarInitialLabel = ctdozlite_make_label(
        NSMakeRect(0, 11, 44, 22),
        [NSFont systemFontOfSize:17.0 weight:NSFontWeightSemibold],
        [NSColor whiteColor]
    );
    self.avatarInitialLabel.alignment = NSTextAlignmentCenter;
    [self.avatarFallbackView addSubview:self.avatarInitialLabel];
    [self.contentRoot addSubview:self.avatarFallbackView];

    self.avatarImageView = [[NSImageView alloc] initWithFrame:NSMakeRect(14, 38, 44, 44)];
    self.avatarImageView.imageScaling = NSImageScaleProportionallyUpOrDown;
    self.avatarImageView.wantsLayer = YES;
    self.avatarImageView.layer.cornerRadius = 22.0;
    self.avatarImageView.layer.masksToBounds = YES;
    self.avatarImageView.hidden = YES;
    [self.contentRoot addSubview:self.avatarImageView];

    self.callerLabel = ctdozlite_make_label(
        NSMakeRect(70, 41, kCallPopupW - 84, 20),
        [NSFont systemFontOfSize:14.5 weight:NSFontWeightSemibold],
        [NSColor labelColor]
    );
    [self.contentRoot addSubview:self.callerLabel];

    self.statusLabel = ctdozlite_make_label(
        NSMakeRect(70, 62, kCallPopupW - 84, 16),
        [NSFont systemFontOfSize:12.0 weight:NSFontWeightRegular],
        [NSColor secondaryLabelColor]
    );
    self.statusLabel.stringValue = @"Đang đổ chuông…";
    [self.contentRoot addSubview:self.statusLabel];

    self.declineBtn = [[NSButton alloc] initWithFrame:NSMakeRect(14, 92, 162, 32)];
    self.declineBtn.bordered = NO;
    self.declineBtn.wantsLayer = YES;
    self.declineBtn.layer.cornerRadius = 9.0;
    self.declineBtn.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.89 green:0.22 blue:0.21 alpha:1.0].CGColor;
    self.declineBtn.attributedTitle = ctdozlite_centered_btn_title(@"Từ chối", 12.5, [NSColor whiteColor]);
    self.declineBtn.target = self;
    self.declineBtn.action = @selector(handleDecline:);
    [self.contentRoot addSubview:self.declineBtn];

    self.acceptCamOffBtn = [[NSButton alloc] initWithFrame:NSMakeRect(126, 92, 108, 32)];
    self.acceptCamOffBtn.bordered = NO;
    self.acceptCamOffBtn.wantsLayer = YES;
    self.acceptCamOffBtn.layer.cornerRadius = 9.0;
    self.acceptCamOffBtn.target = self;
    self.acceptCamOffBtn.action = @selector(handleAcceptCamOff:);
    self.acceptCamOffBtn.hidden = YES;
    [self.contentRoot addSubview:self.acceptCamOffBtn];

    self.acceptBtn = [[NSButton alloc] initWithFrame:NSMakeRect(188, 92, 162, 32)];
    self.acceptBtn.bordered = NO;
    self.acceptBtn.wantsLayer = YES;
    self.acceptBtn.layer.cornerRadius = 9.0;
    self.acceptBtn.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.11 green:0.73 blue:0.33 alpha:1.0].CGColor;
    self.acceptBtn.attributedTitle = ctdozlite_centered_btn_title(@"Nghe máy", 12.5, [NSColor whiteColor]);
    self.acceptBtn.target = self;
    self.acceptBtn.action = @selector(handleAccept:);
    [self.contentRoot addSubview:self.acceptBtn];

    self.muteBtn = [[NSButton alloc] initWithFrame:NSMakeRect(14, 92, 116, 32)];
    self.muteBtn.bordered = NO;
    self.muteBtn.wantsLayer = YES;
    self.muteBtn.layer.cornerRadius = 9.0;
    self.muteBtn.target = self;
    self.muteBtn.action = @selector(handleToggleMute:);
    self.muteBtn.hidden = YES;
    [self.contentRoot addSubview:self.muteBtn];

    self.openAppBtn = [[NSButton alloc] initWithFrame:NSMakeRect(138, 92, 96, 32)];
    self.openAppBtn.bordered = NO;
    self.openAppBtn.wantsLayer = YES;
    self.openAppBtn.layer.cornerRadius = 9.0;
    self.openAppBtn.target = self;
    self.openAppBtn.action = @selector(handleOpenApp:);
    self.openAppBtn.hidden = YES;
    [self.contentRoot addSubview:self.openAppBtn];

    self.hangupBtn = [[NSButton alloc] initWithFrame:NSMakeRect(242, 92, 108, 32)];
    self.hangupBtn.bordered = NO;
    self.hangupBtn.wantsLayer = YES;
    self.hangupBtn.layer.cornerRadius = 9.0;
    self.hangupBtn.layer.backgroundColor =
        [NSColor colorWithSRGBRed:0.89 green:0.22 blue:0.21 alpha:1.0].CGColor;
    self.hangupBtn.attributedTitle = ctdozlite_centered_btn_title(@"Kết thúc", 12.5, [NSColor whiteColor]);
    self.hangupBtn.target = self;
    self.hangupBtn.action = @selector(handleHangup:);
    self.hangupBtn.hidden = YES;
    [self.contentRoot addSubview:self.hangupBtn];

    NSString *soundPath = @"/System/Library/Sounds/Glass.aiff";
    if (![[NSFileManager defaultManager] fileExistsAtPath:soundPath]) {
        soundPath = @"/System/Library/Sounds/Ping.aiff";
    }
    if ([[NSFileManager defaultManager] fileExistsAtPath:soundPath]) {
        self.ringSound = [[NSSound alloc] initWithContentsOfFile:soundPath byReference:YES];
    } else {
        self.ringSound = [NSSound soundNamed:@"Glass"];
    }

    self.panel.contentView = self.effectView;
    return self;
}

- (void)refreshActiveMuteButton {
    if (self.activeMicMuted) {
        self.muteBtn.layer.backgroundColor =
            [NSColor colorWithSRGBRed:0.92 green:0.52 blue:0.12 alpha:1.0].CGColor;
        self.muteBtn.attributedTitle = ctdozlite_centered_btn_title(@"Đã tắt mic", 12.0, [NSColor whiteColor]);
    } else {
        self.muteBtn.layer.backgroundColor = self.lastDarkMode
            ? [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.14].CGColor
            : [NSColor colorWithSRGBRed:0.06 green:0.09 blue:0.16 alpha:0.08].CGColor;
        NSColor *fg = self.lastDarkMode ? [NSColor whiteColor] : [NSColor labelColor];
        self.muteBtn.attributedTitle = ctdozlite_centered_btn_title(@"Tắt mic", 12.0, fg);
    }
}

- (void)applyThemeDark:(BOOL)darkMode {
    self.lastDarkMode = darkMode;
    NSAppearance *appearance = [NSAppearance appearanceNamed:(darkMode ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua)];
    self.panel.appearance = appearance;
    self.effectView.appearance = appearance;
    self.effectView.material = darkMode ? NSVisualEffectMaterialHUDWindow : NSVisualEffectMaterialPopover;
    self.effectView.layer.borderColor = darkMode
        ? [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.16].CGColor
        : [NSColor colorWithSRGBRed:0.06 green:0.09 blue:0.16 alpha:0.14].CGColor;
    self.acceptCamOffBtn.layer.backgroundColor = darkMode
        ? [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.14].CGColor
        : [NSColor colorWithSRGBRed:0.06 green:0.09 blue:0.16 alpha:0.08].CGColor;
    NSColor *neutralFg = darkMode ? [NSColor whiteColor] : [NSColor labelColor];
    self.acceptCamOffBtn.attributedTitle = ctdozlite_centered_btn_title(@"Tắt cam", 12.0, neutralFg);
    self.openAppBtn.layer.backgroundColor = darkMode
        ? [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.14].CGColor
        : [NSColor colorWithSRGBRed:0.06 green:0.09 blue:0.16 alpha:0.08].CGColor;
    self.openAppBtn.attributedTitle = ctdozlite_centered_btn_title(@"Mở app", 12.0, neutralFg);
    [self refreshActiveMuteButton];
}

- (void)layoutButtonsForVideo:(BOOL)isVideo {
    self.currentIsVideo = isVideo;
    self.muteBtn.hidden = YES;
    self.openAppBtn.hidden = YES;
    self.hangupBtn.hidden = YES;
    self.declineBtn.hidden = NO;
    self.acceptBtn.hidden = NO;
    if (isVideo) {
        self.declineBtn.frame = NSMakeRect(14, 92, 104, 32);
        self.acceptCamOffBtn.frame = NSMakeRect(126, 92, 108, 32);
        self.acceptCamOffBtn.hidden = NO;
        self.acceptBtn.frame = NSMakeRect(242, 92, 108, 32);
        self.acceptBtn.attributedTitle = ctdozlite_centered_btn_title(@"Bật cam", 12.5, [NSColor whiteColor]);
    } else {
        self.declineBtn.frame = NSMakeRect(14, 92, 162, 32);
        self.acceptCamOffBtn.hidden = YES;
        self.acceptBtn.frame = NSMakeRect(188, 92, 162, 32);
        self.acceptBtn.attributedTitle = ctdozlite_centered_btn_title(@"Nghe máy", 12.5, [NSColor whiteColor]);
    }
}

- (void)layoutButtonsForActiveCall {
    self.declineBtn.hidden = YES;
    self.acceptCamOffBtn.hidden = YES;
    self.acceptBtn.hidden = YES;
    self.muteBtn.hidden = NO;
    self.openAppBtn.hidden = NO;
    self.hangupBtn.hidden = NO;
    [self refreshActiveMuteButton];
}

- (void)updateActiveStatusLabel {
    if (!self.inActiveCallMode) {
        return;
    }
    NSString *prefix = self.activeStatusPrefix.length > 0 ? self.activeStatusPrefix : @"Đang trong cuộc gọi";
    if (self.activeConnected && self.connectedSince != nil) {
        NSInteger secs = (NSInteger)MAX(0.0, [[NSDate date] timeIntervalSinceDate:self.connectedSince]);
        NSInteger mins = secs / 60;
        NSInteger rem = secs % 60;
        self.statusLabel.stringValue = [NSString stringWithFormat:@"%@ · %02ld:%02ld", prefix, (long)mins, (long)rem];
    } else {
        self.statusLabel.stringValue = prefix;
    }
}

- (void)positionTopRight {
    NSScreen *screen = [NSScreen mainScreen];
    if (screen == nil) {
        NSArray<NSScreen *> *screens = [NSScreen screens];
        if (screens.count > 0) {
            screen = screens.firstObject;
        }
    }
    if (screen == nil) {
        return;
    }
    NSRect vf = screen.visibleFrame;
    CGFloat x = NSMaxX(vf) - kCallPopupW - 16.0;
    CGFloat y = NSMaxY(vf) - kCallPopupH - 14.0;
    [self.panel setFrameOrigin:NSMakePoint(x, y)];
}

- (void)stopRingtone {
    [self.ringTimer invalidate];
    self.ringTimer = nil;
    [self.ringEchoTimer invalidate];
    self.ringEchoTimer = nil;
    [self.ringSound stop];
}

- (void)playRingDoubleChime {
    if (self.ringSound == nil || !self.panel.isVisible) {
        return;
    }
    [self.ringSound stop];
    [self.ringSound play];
    [self.ringEchoTimer invalidate];
    __weak typeof(self) weakSelf = self;
    self.ringEchoTimer = [NSTimer scheduledTimerWithTimeInterval:0.42
                                                         repeats:NO
                                                           block:^(__unused NSTimer *t) {
        if (weakSelf != nil && weakSelf.panel.isVisible && weakSelf.ringSound != nil) {
            [weakSelf.ringSound stop];
            [weakSelf.ringSound play];
        }
    }];
}

- (void)startRingtone {
    if (self.ringTimer != nil) {
        return;
    }
    [self playRingDoubleChime];
    __weak typeof(self) weakSelf = self;
    self.ringTimer = [NSTimer scheduledTimerWithTimeInterval:2.4
                                                     repeats:YES
                                                       block:^(__unused NSTimer *t) {
        [weakSelf playRingDoubleChime];
    }];
}

- (void)showWithCallId:(uint64_t)callId
                caller:(NSString *)callerName
            avatarPath:(NSString *)avatarPath
               isVideo:(BOOL)isVideo
               isGroup:(BOOL)isGroup
             playSound:(BOOL)playSound
              darkMode:(BOOL)darkMode {
    if (callId != 0 && callId == self.dismissedCallId) {
        return;
    }
    if (self.inActiveCallMode && (callId == 0 || callId == self.currentCallId)) {
        return;
    }
    BOOL sameActiveCall = self.panel.isVisible && !self.inActiveCallMode && (callId == 0 || callId == self.currentCallId);
    self.inActiveCallMode = NO;
    self.currentIsGroup = isGroup;
    [self.durationTimer invalidate];
    self.durationTimer = nil;
    self.connectedSince = nil;
    if (callId != 0) {
        self.currentCallId = callId;
    }
    if (!sameActiveCall) {
        atomic_store(&g_incoming_call_pending_action, 0);
    }

    [self applyThemeDark:darkMode];
    [self layoutButtonsForVideo:isVideo];
    if (!sameActiveCall) {
        [self positionTopRight];
    }

    NSString *displayCaller = callerName.length > 0 ? callerName : @"Người dùng Zalo";
    self.callerLabel.stringValue = displayCaller;
    if (isGroup) {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi nhóm đến";
    } else if (isVideo) {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi video đến";
    } else {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi thoại đến";
    }
    self.statusLabel.stringValue = isVideo ? @"Cuộc gọi video đang đổ chuông…" : @"Đang đổ chuông…";

    NSImage *avImg = nil;
    if (avatarPath.length > 0 && [[NSFileManager defaultManager] fileExistsAtPath:avatarPath]) {
        avImg = [[NSImage alloc] initWithContentsOfFile:avatarPath];
    }
    if (avImg != nil) {
        self.avatarImageView.image = avImg;
        self.avatarImageView.hidden = NO;
        self.avatarFallbackView.hidden = YES;
    } else if (!sameActiveCall || self.avatarImageView.hidden) {
        self.avatarImageView.hidden = YES;
        self.avatarFallbackView.hidden = NO;
        self.avatarFallbackView.layer.backgroundColor = ctdozlite_avatar_color_for(displayCaller).CGColor;
        NSString *initial = @"?";
        if (displayCaller.length > 0) {
            NSRange r = [displayCaller rangeOfComposedCharacterSequenceAtIndex:0];
            initial = [[displayCaller substringWithRange:r] uppercaseString];
        }
        self.avatarInitialLabel.stringValue = initial;
    }

    [self.panel orderFrontRegardless];

    if (playSound) {
        [self startRingtone];
    } else {
        [self stopRingtone];
    }

    if (self.pulseTimer == nil) {
        self.pulsePhase = 0.0;
        __weak typeof(self) weakSelf = self;
        self.pulseTimer = [NSTimer scheduledTimerWithTimeInterval:0.08
                                                          repeats:YES
                                                            block:^(__unused NSTimer *t) {
            if (weakSelf == nil || !weakSelf.panel.isVisible) {
                return;
            }
            weakSelf.pulsePhase += 0.22;
            CGFloat alpha = (CGFloat)(0.35 + 0.65 * (0.5 + 0.5 * sin(weakSelf.pulsePhase)));
            weakSelf.avatarRingView.alphaValue = alpha;
            weakSelf.liveDot.alphaValue = alpha;
        }];
    }

    if (!sameActiveCall) {
        [self.autoDismissTimer invalidate];
        __weak typeof(self) weakSelf = self;
        self.autoDismissTimer = [NSTimer scheduledTimerWithTimeInterval:62.0
                                                                repeats:NO
                                                                  block:^(__unused NSTimer *t) {
            [weakSelf hidePanel];
        }];
    }
}

- (void)showActiveCallWithCaller:(NSString *)callerName
                      avatarPath:(NSString *)avatarPath
                         isVideo:(BOOL)isVideo
                         isGroup:(BOOL)isGroup
                      statusText:(NSString *)statusText
                       connected:(BOOL)connected
                        micMuted:(BOOL)micMuted
                        darkMode:(BOOL)darkMode {
    BOOL wasVisible = self.panel.isVisible;
    BOOL wasConnected = self.inActiveCallMode && self.activeConnected;
    self.inActiveCallMode = YES;
    self.currentIsVideo = isVideo;
    self.currentIsGroup = isGroup;
    self.activeConnected = connected;
    self.activeMicMuted = micMuted;
    if (self.currentCallId != 0) {
        self.dismissedCallId = self.currentCallId;
    }

    [self stopRingtone];
    [self.autoDismissTimer invalidate];
    self.autoDismissTimer = nil;

    [self applyThemeDark:darkMode];
    [self layoutButtonsForActiveCall];
    if (!wasVisible) {
        [self positionTopRight];
    }

    NSString *displayCaller = callerName.length > 0 ? callerName : self.callerLabel.stringValue;
    if (displayCaller.length == 0) {
        displayCaller = @"Người dùng Zalo";
    }
    self.callerLabel.stringValue = displayCaller;
    if (isGroup) {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi nhóm";
    } else if (isVideo) {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi video";
    } else {
        self.headerLabel.stringValue = @"ctdozlite · Cuộc gọi thoại";
    }
    self.activeStatusPrefix = statusText.length > 0 ? statusText : (connected ? @"Đang trong cuộc gọi" : @"Đang kết nối…");

    if (connected) {
        if (!wasConnected || self.connectedSince == nil) {
            self.connectedSince = [NSDate date];
        }
        if (self.durationTimer == nil) {
            __weak typeof(self) weakSelf = self;
            self.durationTimer = [NSTimer scheduledTimerWithTimeInterval:0.5
                                                                 repeats:YES
                                                                   block:^(__unused NSTimer *t) {
                [weakSelf updateActiveStatusLabel];
            }];
        }
    } else {
        [self.durationTimer invalidate];
        self.durationTimer = nil;
        self.connectedSince = nil;
    }
    [self updateActiveStatusLabel];

    NSImage *avImg = nil;
    if (avatarPath.length > 0 && [[NSFileManager defaultManager] fileExistsAtPath:avatarPath]) {
        avImg = [[NSImage alloc] initWithContentsOfFile:avatarPath];
    }
    if (avImg != nil) {
        self.avatarImageView.image = avImg;
        self.avatarImageView.hidden = NO;
        self.avatarFallbackView.hidden = YES;
    } else if (!wasVisible || self.avatarImageView.hidden) {
        self.avatarImageView.hidden = YES;
        self.avatarFallbackView.hidden = NO;
        self.avatarFallbackView.layer.backgroundColor = ctdozlite_avatar_color_for(displayCaller).CGColor;
        NSString *initial = @"?";
        if (displayCaller.length > 0) {
            NSRange r = [displayCaller rangeOfComposedCharacterSequenceAtIndex:0];
            initial = [[displayCaller substringWithRange:r] uppercaseString];
        }
        self.avatarInitialLabel.stringValue = initial;
    }

    self.avatarRingView.alphaValue = 0.9;
    self.liveDot.alphaValue = 1.0;
    if (self.pulseTimer == nil) {
        self.pulsePhase = 0.0;
        __weak typeof(self) weakSelf = self;
        self.pulseTimer = [NSTimer scheduledTimerWithTimeInterval:0.12
                                                          repeats:YES
                                                            block:^(__unused NSTimer *t) {
            if (weakSelf == nil || !weakSelf.panel.isVisible) {
                return;
            }
            weakSelf.pulsePhase += 0.16;
            CGFloat alpha = (CGFloat)(0.45 + 0.55 * (0.5 + 0.5 * sin(weakSelf.pulsePhase)));
            weakSelf.liveDot.alphaValue = alpha;
            weakSelf.avatarRingView.alphaValue = weakSelf.inActiveCallMode ? 0.85 : alpha;
        }];
    }

    [self.panel orderFrontRegardless];
}

- (void)hidePanel {
    if (self.currentCallId != 0) {
        self.dismissedCallId = self.currentCallId;
    }
    self.inActiveCallMode = NO;
    self.activeConnected = NO;
    self.activeMicMuted = NO;
    self.connectedSince = nil;
    [self stopRingtone];
    [self.pulseTimer invalidate];
    self.pulseTimer = nil;
    [self.autoDismissTimer invalidate];
    self.autoDismissTimer = nil;
    [self.durationTimer invalidate];
    self.durationTimer = nil;
    [self.panel orderOut:nil];
}

- (void)bringMainWindowFront {
    NSApplication *app = [NSApplication sharedApplication];
    [app unhide:nil];
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [app activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
    NSWindow *fallback = nil;
    for (NSWindow *win in [app windows]) {
        if (win == self.panel) {
            continue;
        }
        NSString *title = [win title];
        if (title != nil &&
            ([title isEqualToString:@"ctdozlite"] ||
             ([title hasPrefix:@"("] && [title hasSuffix:@") ctdozlite"]))) {
            if ([win isMiniaturized]) {
                [win deminiaturize:nil];
            }
            [win makeKeyAndOrderFront:nil];
            return;
        }
        if (fallback == nil && [win canBecomeMainWindow]) {
            fallback = win;
        }
    }
    if (fallback != nil) {
        if ([fallback isMiniaturized]) {
            [fallback deminiaturize:nil];
        }
        [fallback makeKeyAndOrderFront:nil];
    }
}

- (void)notifyCallbackAction:(int)action {
    atomic_store(&g_incoming_call_pending_action, action);
    if (g_incoming_call_cb != NULL) {
        g_incoming_call_cb(action);
    } else if (g_macos_theme_cb != NULL) {
        g_macos_theme_cb();
    }
}

- (void)handleAccept:(id)sender {
    (void)sender;
    [self showActiveCallWithCaller:self.callerLabel.stringValue
                        avatarPath:nil
                           isVideo:self.currentIsVideo
                           isGroup:self.currentIsGroup
                        statusText:@"Đang kết nối cuộc gọi…"
                         connected:NO
                          micMuted:NO
                          darkMode:self.lastDarkMode];
    [self bringMainWindowFront];
    [self notifyCallbackAction:1];
}

- (void)handleDecline:(id)sender {
    (void)sender;
    [self hidePanel];
    [self notifyCallbackAction:2];
}

- (void)handleAcceptCamOff:(id)sender {
    (void)sender;
    [self showActiveCallWithCaller:self.callerLabel.stringValue
                        avatarPath:nil
                           isVideo:self.currentIsVideo
                           isGroup:self.currentIsGroup
                        statusText:@"Đang kết nối cuộc gọi…"
                         connected:NO
                          micMuted:NO
                          darkMode:self.lastDarkMode];
    [self bringMainWindowFront];
    [self notifyCallbackAction:3];
}

- (void)handleHangup:(id)sender {
    (void)sender;
    [self hidePanel];
    [self notifyCallbackAction:4];
}

- (void)handleToggleMute:(id)sender {
    (void)sender;
    self.activeMicMuted = !self.activeMicMuted;
    [self refreshActiveMuteButton];
    [self notifyCallbackAction:(self.activeMicMuted ? 5 : 6)];
}

- (void)handleOpenApp:(id)sender {
    (void)sender;
    [self bringMainWindowFront];
    [self notifyCallbackAction:7];
}

@end

void ctdozlite_macos_set_incoming_call_callback(ctdozlite_incoming_call_cb cb) {
    g_incoming_call_cb = cb;
}

void ctdozlite_macos_show_incoming_call(
    uint64_t call_id,
    const char *caller_name_utf8,
    const char *avatar_path_utf8,
    int is_video,
    int is_group,
    int play_sound,
    int dark_mode
) {
    if (NSApp == nil) {
        return;
    }
    @autoreleasepool {
        NSString *caller = caller_name_utf8 != NULL ? [NSString stringWithUTF8String:caller_name_utf8] : @"";
        NSString *avatar = avatar_path_utf8 != NULL ? [NSString stringWithUTF8String:avatar_path_utf8] : @"";
        BOOL dark = (dark_mode < 0) ? (ctdozlite_macos_is_system_dark_mode() != 0) : (dark_mode != 0);
        void (^work)(void) = ^{
            if (g_incoming_call_panel == nil) {
                g_incoming_call_panel = [[CtdozIncomingCallController alloc] init];
            }
            [g_incoming_call_panel showWithCallId:call_id
                                           caller:caller
                                       avatarPath:avatar
                                          isVideo:(is_video != 0)
                                          isGroup:(is_group != 0)
                                        playSound:(play_sound != 0)
                                         darkMode:dark];
        };
        if ([NSThread isMainThread]) {
            work();
        } else {
            dispatch_async(dispatch_get_main_queue(), work);
        }
    }
}

void ctdozlite_macos_show_active_call_hud(
    const char *caller_name_utf8,
    const char *avatar_path_utf8,
    int is_video,
    int is_group,
    const char *status_utf8,
    int connected,
    int mic_muted,
    int dark_mode
) {
    if (NSApp == nil) {
        return;
    }
    @autoreleasepool {
        NSString *caller = caller_name_utf8 != NULL ? [NSString stringWithUTF8String:caller_name_utf8] : @"";
        NSString *avatar = avatar_path_utf8 != NULL ? [NSString stringWithUTF8String:avatar_path_utf8] : @"";
        NSString *status = status_utf8 != NULL ? [NSString stringWithUTF8String:status_utf8] : @"";
        BOOL dark = (dark_mode < 0) ? (ctdozlite_macos_is_system_dark_mode() != 0) : (dark_mode != 0);
        void (^work)(void) = ^{
            if (g_incoming_call_panel == nil) {
                g_incoming_call_panel = [[CtdozIncomingCallController alloc] init];
            }
            [g_incoming_call_panel showActiveCallWithCaller:caller
                                                 avatarPath:avatar
                                                    isVideo:(is_video != 0)
                                                    isGroup:(is_group != 0)
                                                 statusText:status
                                                  connected:(connected != 0)
                                                   micMuted:(mic_muted != 0)
                                                   darkMode:dark];
        };
        if ([NSThread isMainThread]) {
            work();
        } else {
            dispatch_async(dispatch_get_main_queue(), work);
        }
    }
}

void ctdozlite_macos_hide_incoming_call(void) {
    if (NSApp == nil) {
        return;
    }
    void (^work)(void) = ^{
        if (g_incoming_call_panel != nil) {
            [g_incoming_call_panel hidePanel];
        }
    };
    if ([NSThread isMainThread]) {
        work();
    } else {
        dispatch_async(dispatch_get_main_queue(), work);
    }
}

int ctdozlite_macos_poll_incoming_call_action(void) {
    return atomic_exchange(&g_incoming_call_pending_action, 0);
}
