-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("chat")

local MOST_KEPT = 1000
local VISITS = "options.log.visits"
local LOUDER = { say = "yell", yell = "whisper", whisper = "say" }

-- What the player wrote before, and which of them is in the field; one more than there are for a new text.
local history = {}
local place = 1

local function remember(text)
    if history[#history] ~= text then
        table.insert(history, text)
        if #history > MOST_KEPT then
            table.remove(history, 1)
        end
    end
    place = #history + 1
end

local function recall(by)
    local other = math.clamp(place + by, 1, #history + 1)
    if other ~= place then
        place = other
        state.set("chat-input.text", history[place] or "")
    end
end

local function send()
    local mode = state.get("chat-input.mode")
    if mode == "off" then
        -- Only for one text.
        state.set("chat-input.mode", "temporary")
        return
    end
    local text = state.get("chat-input.text")
    if string.find(text, "%S") then
        chat.say(text, state.get("chat-input.voice"))
        remember(text)
        state.set("chat-input.text", "")
    end
    if mode == "temporary" then
        state.set("chat-input.mode", "off")
    end
end

window:on("submit", "*", send)

window:on("cancel", "*", function()
    if state.get("chat-input.mode") == "temporary" then
        state.set("chat-input.mode", "off")
    end
end)

window:on("up", "*", function()
    recall(-1)
end)

window:on("down", "*", function()
    recall(1)
end)

window:on("click", "#mode", function()
    state.set("chat-input.mode", if state.get("chat-input.mode") == "on" then "off" else "on")
end)

window:on("click", "#voice", function()
    state.set("chat-input.voice", LOUDER[state.get("chat-input.voice")] or "say")
end)

window:on("click", ".tab", function(event)
    chat.show(event.item.id)
end)

-- In the order of the official client.
window:on("right-click", ".tab", function(event)
    local tab = event.item
    local reads_visits = state.get(VISITS) == true
    local entries = { { id = "clear", tr = "context-menu.clear-chat" } }
    if tab.kind ~= "local" and tab.kind ~= "log" then
        table.insert(entries, { id = "close", tr = "context-menu.close-chat" })
    end
    if tab["is-guild"] then
        table.insert(entries, { id = "guild", tr = "context-menu.edit-guild-message" })
    end
    if tab["has-visits"] then
        local name = if reads_visits then "hide-visits" else "show-visits"
        table.insert(entries, { id = "visits", tr = "context-menu." .. name })
    end
    ui.menu(entries, function(id)
        if id == "clear" then
            chat.clear(tab.id)
        elseif id == "close" then
            chat.close(tab.id)
        elseif id == "guild" then
            chat.edit_guild_message()
        else
            state.set(VISITS, not reads_visits)
        end
    end)
end)

window:on("click", "#close", function()
    chat.close(state.get("chat.shown"))
end)

window:on("click", "#new", chat.ask_channels)
window:on("next", "*", chat.show_next)
window:on("previous", "*", chat.show_previous)
