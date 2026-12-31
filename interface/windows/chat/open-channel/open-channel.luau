-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("open-channel")

local function move(by)
    local channels = state.get("open-channel.list") or {}
    for index, channel in channels do
        if channel.number == state.get("open-channel.chosen") then
            local other = channels[math.clamp(index + by, 1, #channels)]
            state.set("open-channel.chosen", other.number)
            return
        end
    end
end

-- A name that was written goes before what is chosen in the list.
local function open()
    local name = state.get("open-channel.name") or ""
    local chosen = state.get("open-channel.chosen")
    if string.find(name, "%S") then
        chat.open_private(name)
    elseif chosen then
        chat.open_channel(chosen)
    end
    window:close()
end

window:on("click", ".channel", function(event)
    state.set("open-channel.chosen", event.item.number)
end)

window:on("double-click", ".channel", function(event)
    chat.open_channel(event.item.number)
    window:close()
end)

window:on("up", "*", function()
    move(-1)
end)

window:on("down", "*", function()
    move(1)
end)

local function close()
    window:close()
end

window:on("submit", "*", open)
window:on("click", "#ok", open)
window:on("cancel", "*", close)
window:on("click", "#cancel", close)
