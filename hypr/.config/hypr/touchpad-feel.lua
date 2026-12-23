-- What input-feel.lua sets for every pointer, put right for the touchpads. A file of its own:
-- mars-core runs it again (hyprctl eval dofile) when a touchpad is plugged in, and running all of
-- input-feel.lua then would undo what user.lua set.
for _, name in ipairs(dofile(mars_hypr_dir .. "touchpads.lua")()) do
    hl.device({
        name = name,
        sensitivity = mars_touchpad_sensitivity,
        accel_profile = "adaptive",
        left_handed = false,
    })
end
