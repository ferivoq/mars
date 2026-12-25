-- Two keys only show themselves when pressed: a built-in keyboard always claims a number pad, and a
-- Copilot key is no key of its own (copilot-key.lua). While Settings shows the keyboard, mars-core
-- runs this file, and this tells it when one of them is let go, as Hyprland events:
--   custom>>mars-key number-pad KEYBOARD
--   custom>>mars-key copilot HOLDS BURST_MS CODE,CODE,... KEYBOARD
-- Nothing else that is typed leaves here. mars_stop_watching_keys() ends it. On the release, not the
-- press: Hyprland calls this before it notes which keyboard is in use.
local XKB_OFFSET = 8
local F23 = 193
-- a tap by hand keeps a key down longer than firmware that sends press and release at once
local HELD_FROM_MS = 20
-- firmware sends the whole press at once; a modifier held by hand came earlier and is no part of it
local BURST_UP_TO_MS = 30
local MODIFIERS = { [29] = true, [97] = true, [42] = true, [54] = true, [56] = true, [100] = true, [125] = true, [126] = true }
local SUPERS = { [125] = true, [126] = true }
local NUMBER_PAD = {}
for code = 71, 83 do
    NUMBER_PAD[code] = true
end

local function keyboard_in_use()
    for _, device in ipairs(hl.get_devices()) do
        if device.type == "keyboard" and device.main then
            return device.name
        end
    end
end

local function tell(what)
    local keyboard = keyboard_in_use()
    if keyboard then
        hl.dispatch(hl.dsp.event("mars-key " .. what .. " " .. keyboard))
    end
end

if mars_stop_watching_keys then
    mars_stop_watching_keys()
end

local down, since, copilot = {}, nil, nil

-- F23 alone, or with only Shift held, is a touchpad key
local function super_is_down()
    for _, code in ipairs(down) do
        if SUPERS[code] then
            return true
        end
    end
    return false
end

local function pressed(code, at)
    if MODIFIERS[code] then
        since = #down == 0 and at or since
        down[#down + 1] = code
    elseif code == F23 and super_is_down() then
        local burst = at - since
        if burst <= BURST_UP_TO_MS then
            copilot = { press = table.concat(down, ",") .. "," .. F23, at = at, burst = burst }
        end
    end
end

local function released(code, at)
    if MODIFIERS[code] then
        for place, held in ipairs(down) do
            if held == code then
                table.remove(down, place)
                break
            end
        end
    elseif code == F23 and copilot then
        local holds = at - copilot.at >= HELD_FROM_MS
        tell(("copilot %s %d %s"):format(holds, copilot.burst, copilot.press))
        copilot = nil
    elseif NUMBER_PAD[code] then
        tell("number-pad")
    end
end

local watch = hl.on("input.keyboard.key", function(keycode, at, state)
    local heard = state == 1 and pressed or released
    heard(keycode - XKB_OFFSET, at)
end)

function mars_stop_watching_keys()
    watch:remove()
    mars_stop_watching_keys = nil
end
