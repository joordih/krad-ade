#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>

@interface PanelWheel : NSEvent
@property NSPoint point;
@property (weak) NSWindow *target;
@end

@implementation PanelWheel
- (NSEventType)type { return NSEventTypeScrollWheel; }
- (NSWindow *)window { return self.target; }
- (NSInteger)windowNumber { return self.target.windowNumber; }
- (NSPoint)locationInWindow { return self.point; }
- (NSTimeInterval)timestamp { return NSProcessInfo.processInfo.systemUptime; }
- (NSEventModifierFlags)modifierFlags { return 0; }
- (CGFloat)scrollingDeltaY { return -30; }
- (CGFloat)scrollingDeltaX { return 0; }
- (BOOL)hasPreciseScrollingDeltas { return YES; }
- (NSEventPhase)phase { return NSEventPhaseNone; }
- (NSEventPhase)momentumPhase { return NSEventPhaseNone; }
@end

static void after(double seconds, dispatch_block_t action) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, seconds * NSEC_PER_SEC), dispatch_get_main_queue(), action);
}

static void tap(NSWindow *window, NSPoint point) {
    point.y = window.contentView.bounds.size.height - point.y;
    for (NSNumber *type in @[@(NSEventTypeLeftMouseDown), @(NSEventTypeLeftMouseUp)]) {
        NSEvent *event = [NSEvent mouseEventWithType:type.integerValue location:point modifierFlags:0
            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
            context:nil eventNumber:1 clickCount:1 pressure:1];
        [window sendEvent:event];
    }
}

static void scroll(NSWindow *window) {
    PanelWheel *event = [PanelWheel new];
    event.target = window;
    event.point = NSMakePoint(1250, window.contentView.bounds.size.height - 450);
    NSView *view = [window.contentView hitTest:event.point];
    fprintf(stderr, "wheel %.6f\n", CACurrentMediaTime());
    [view scrollWheel:event];
}

__attribute__((constructor))
static void startTest(void) {
    if (!getenv("RUNE_CHANGES_BENCH")) return;
    after(1.0, ^{
        NSWindow *window = NSApp.mainWindow;
        fprintf(stderr, "window %ld %.0f %.0f\n", window.windowNumber,
                window.contentView.bounds.size.width, window.contentView.bounds.size.height);
        if (!window || window.contentView.bounds.size.width != 1440) return;
        tap(window, NSMakePoint(100, 178));
        after(1.0, ^{ tap(window, NSMakePoint(1416, 70)); });
        after(3.0, ^{
            __block int count = 0;
            NSTimer *timer = [NSTimer timerWithTimeInterval:1.0 / 60.0 repeats:YES block:^(NSTimer *tick) {
                scroll(window);
                if (++count == 120) [tick invalidate];
            }];
            [NSRunLoop.mainRunLoop addTimer:timer forMode:NSRunLoopCommonModes];
        });
    });
}
