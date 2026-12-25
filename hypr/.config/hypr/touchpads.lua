-- The touchpads this machine has, by the names Hyprland gives them, for touchpad-feel.lua: Hyprland has
-- no touchpad-only speed, and a config is read before Hyprland has opened any device, so they come
-- from the kernel's list. Hyprland's name is the kernel's in lower case with dashes for spaces, and
-- a "-1", "-2" after it when another device has that name already (a mouse and a touchpad of one
-- receiver), in the order they arrived. That order isn't known here, so each is named every way.
local SAME_NAME_MOST = 2
local POINTER, DIRECT = 1, 2

local function hyprland_name(name)
    return (name:gsub("[ ,\n]", "-"):lower())
end

return function(path)
    local names = {}
    local file = io.open(path or "/proc/bus/input/devices")
    if not file then
        return names
    end
    local name, moves_a_pointer
    for line in file:lines() do
        name = line:match('^N: Name="(.*)"$') or name
        local properties = line:match("^B: PROP=(%x+)$")
        if properties then
            local bits = tonumber(properties, 16)
            moves_a_pointer = bits & POINTER ~= 0 and bits & DIRECT == 0
        end
        -- a pointing stick is a pointer too, but it has no surface to report a place on
        if line:match("^B: ABS=") and moves_a_pointer and name then
            local called = hyprland_name(name)
            names[#names + 1] = called
            for again = 1, SAME_NAME_MOST do
                names[#names + 1] = called .. "-" .. again
            end
        end
        if line == "" then
            name, moves_a_pointer = nil, nil
        end
    end
    file:close()
    return names
end
