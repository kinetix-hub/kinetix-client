-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("quick-phrases")
local MOST = 20

local function phrases()
    return state.get("own.saved.phrases") or {}
end

local function keep(list)
    -- An empty list is still a list; without it the window says that there is nothing.
    state.set("own.saved.phrases", if #list > 0 then list else nil)
end

local function add()
    local text = state.get("own.text") or ""
    local list = phrases()
    if string.find(text, "%S") and #list < MOST then
        table.insert(list, text)
        keep(list)
        state.set("own.text", "")
    end
end

window:on("click", "#add", add)
window:on("submit", "#new", add)

-- Needs the permission "act.chat". It works once for each click.
window:on("click", ".say", function(event)
    chat.say(event.item)
end)

window:on("click", ".remove", function(event)
    local list = phrases()
    local index = table.find(list, event.item)
    if index then
        table.remove(list, index)
        keep(list)
    end
end)
