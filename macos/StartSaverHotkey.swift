import AppKit
import Carbon.HIToolbox

let engine = URL(fileURLWithPath: "/System/Library/CoreServices/ScreenSaverEngine.app")
var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
InstallEventHandler(
    GetApplicationEventTarget(),
    { _, _, _ in
        NSLog("hotkey pressed, starting the screen saver")
        NSWorkspace.shared.openApplication(at: engine, configuration: NSWorkspace.OpenConfiguration())
        return noErr
    }, 1, &pressed, nil, nil)
var hotKey: EventHotKeyRef?
let status = RegisterEventHotKey(
    UInt32(kVK_ANSI_Q), UInt32(controlKey | shiftKey | cmdKey), EventHotKeyID(signature: 0x4D54_5258, id: 1),
    GetApplicationEventTarget(), 0, &hotKey)
NSLog("control-shift-command-Q registration status \(status)")
NSApplication.shared.setActivationPolicy(.accessory)
NSApplication.shared.run()
