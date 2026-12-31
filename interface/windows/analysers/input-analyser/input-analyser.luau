-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("input-analyser")

local function turn(name)
    local path = "layout.analysers." .. name
    state.set(path, not state.get(path))
end

local function is_on(name)
    return state.get("layout.analysers." .. name) == true
end

local function open_menu()
    local function switch(name)
        return { id = name, tr = "analysers.received.show-" .. name, checked = is_on("received." .. name) }
    end
    ui.menu({
        { id = "reset", tr = "analysers.reset" },
        "-",
        switch("graph"),
        switch("kinds"),
        switch("sources"),
        "-",
        { id = "session", tr = if is_on("received.session") then "analysers.show-recent" else "analysers.show-session" },
    }, function(id)
        if id == "reset" then
            game.reset_analyser("received")
        else
            turn("received." .. id)
        end
    end)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)

-- Shows of which kinds the damage of this one is, or hides it again.
window:on("click", ".who", function(event)
    local name = event.item.name
    state.set("analyser-source", if state.get("analyser-source") == name then "" else name)
end)
