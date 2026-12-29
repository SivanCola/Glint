// Print only the state needed for single-screen interactive performance runs.
import AppKit

let session = CGSessionCopyCurrentDictionary() as? [String: Any]
let screens = NSScreen.screens
if session?["CGSSessionScreenIsLocked"] as? Bool == true
    || session?["kCGSSessionOnConsoleKey"] as? Bool == false
    || CGDisplayIsAsleep(CGMainDisplayID()) != 0 {
    print("locked")
} else if screens.count != 1 {
    print("screens")
} else {
    print("ready")
}
