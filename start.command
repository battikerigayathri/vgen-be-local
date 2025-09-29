#!/bin/bash

# Open Warp with 3 tabs running cargo watch commands
osascript <<EOF
tell application "Warp"
    activate

    -- Create new window
    tell application "System Events"
        keystroke "n" using command down
    end tell

    delay 2

    -- First tab - tantra
    tell application "System Events"
        keystroke "cargo watch -w tantra/src -w tantra.yaml -x \"run -p tantra\""
        keystroke return
    end tell

    delay 1

    -- Rename first tab to "Tantra"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Tantra"
        keystroke return
    end tell

    delay 1

    -- Create second tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Second tab - anucha
    tell application "System Events"
        keystroke "cargo watch -w anucha/src -w prajna.anucha.yaml -x \"run -p anucha prajna.anucha.yaml\""
        keystroke return
    end tell

    delay 1

    -- Rename second tab to "Anucha Prajna"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Anucha Prajna"
        keystroke return
    end tell

    delay 1

    -- Create third tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Third tab - prajna
    tell application "System Events"
        keystroke "cargo watch -w prajna/src -x \"run -p prajna\""
        keystroke return
    end tell

    delay 1

    -- Rename third tab to "Prajna"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Prajna"
        keystroke return
    end tell

    delay 1

    -- Create fourth tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Fourth tab - anucha with smriti.anucha.yaml
    tell application "System Events"
        keystroke "cargo watch -w anucha/src -w smriti.anucha.yaml -x \"run -p anucha smriti.anucha.yaml\""
        keystroke return
    end tell

    delay 1

    -- Rename fourth tab to "Anucha Smriti"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Anucha Smriti"
        keystroke return
    end tell

    delay 1

    -- Create fifth tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Fifth tab - smriti
    tell application "System Events"
        keystroke "cargo watch -w smriti/src -x \"run -p smriti\""
        keystroke return
    end tell

    delay 1

    -- Rename fifth tab to "Smriti"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Smriti"
        keystroke return
    end tell

    delay 1

    -- Create sixth tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Sixth tab - anucha with kriya.anucha.yaml
    tell application "System Events"
        keystroke "cargo watch -w anucha/src -w kriya.anucha.yaml -x \"run -p anucha kriya.anucha.yaml\""
        keystroke return
    end tell

    delay 1

    -- Rename sixth tab to "Anucha Kriya"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Anucha Kriya"
        keystroke return
    end tell

    delay 1

    -- Create seventh tab
    tell application "System Events"
        keystroke "t" using command down
    end tell

    delay 2

    -- Seventh tab - kriya
    tell application "System Events"
        keystroke "cargo watch -w kriya/src -x \"run -p kriya\""
        keystroke return
    end tell

    delay 1

    -- Rename seventh tab to "Kriya"
    tell application "System Events"
        key code 125 using {command down, shift down} -- Cmd+Shift+Down to open tab menu
        delay 0.5
        keystroke "Kriya"
        keystroke return
    end tell

end tell
EOF
