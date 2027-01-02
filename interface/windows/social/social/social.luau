-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("social")
local TABS = { "join", "assemble", "friends", "invitations", "search", "badges", "rules" }

local function close()
    window:close()
end

window:on("click", "#close", close)
window:on("cancel", "*", close)

-- Tab goes through the pages.
local function turn(step)
    local at = table.find(TABS, state.get("social-choice.tab")) or 1
    state.set("social-choice.tab", TABS[(at - 1 + step) % #TABS + 1])
end

window:on("next", "*", function()
    turn(1)
end)
window:on("previous", "*", function()
    turn(-1)
end)

window:on("submit", "#social-name", function()
    state.set("social-choice.find", true)
end)

local function ask(entries, account)
    ui.menu(entries, function(id)
        local what, group = id:match("^(%a+):?(%d*)$")
        state.set("social-choice.ask", { what = what, group = tonumber(group) or 0, account = account })
    end)
end

local GROUPS = { { "contacts", 1 }, { "friends", 2 }, { "close", 3 } }

local function show_friend_menu(event)
    local friend = event.item
    local entries = {}
    for _, group in GROUPS do
        local is_there = friend.group == group[1]
        table.insert(entries, { id = "regroup:" .. group[2], tr = "social.menu.to-" .. group[1], disabled = is_there })
    end
    table.insert(entries, "-")
    table.insert(entries, { id = "unfriend", tr = "social.menu.unfriend" })
    ask(entries, friend.account)
end

local function show_received_menu(event)
    ask({
        { id = "accept:1", tr = "social.menu.accept-contacts" },
        { id = "accept:2", tr = "social.menu.accept-friends" },
        { id = "accept:3", tr = "social.menu.accept-close" },
        "-",
        { id = "decline", tr = "social.menu.decline" },
        { id = "block", tr = "social.search.block" },
    }, event.item.account)
end

window:on("click", ".friend-edit", show_friend_menu)
window:on("click", ".received-edit", show_received_menu)

window:on("click", ".sent-edit", function(event)
    ask({ { id = "cancel", tr = "social.menu.cancel" } }, event.item.account)
end)

local function ask_team(what, number)
    state.set("team-choice.ask", { what = what, number = number })
end

window:on("click", ".team-edit", function(event)
    local team = event.item
    local what = if team.status == "outside" then "join" else "leave"
    ui.menu({ { id = what, tr = "social.teams.menu." .. what } }, function(id)
        ask_team(id, team.number)
    end)
end)

local ANSWERS = { { "accept", "accepted" }, { "invite", "invited" }, { "reject", "rejected" } }

window:on("click", ".member-edit", function(event)
    local member = event.item
    local entries = {}
    for _, answer in ANSWERS do
        if member.status ~= answer[2] then
            table.insert(entries, { id = answer[1], tr = "social.teams.menu." .. answer[1] })
        end
    end
    ui.menu(entries, function(id)
        ask_team(id, member.number)
    end)
end)

window:on("click", ".blocked-edit", function(event)
    ask({ { id = "unblock", tr = "social.menu.unblock" } }, event.item.account)
end)
