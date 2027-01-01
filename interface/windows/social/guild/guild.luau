-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("guild")

local function ask(deed)
    state.set("guild-choice.do", deed)
end

window:on("click", "#close", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

window:on("submit", "#guild-invite", function()
    ask("invite")
end)

local looks = {
    { ".invitations table-row", "view-invitation" },
    { ".applications table-row", "view-application" },
    { ".guilds table-row", "view-guild" },
    { ".wars table-row", "view-enemy" },
    { ".offers table-row", "view-enemy" },
    { ".own-events table-row", "change-event" },
}
for _, look in looks do
    window:on("double-click", look[1], function()
        ask(look[2])
    end)
end

local deeds = { "give-rank", "give-title", "hold", "exclude", "pass-leadership" }

-- Somebody of the guild: a message for who is online, and what the character may do with them.
window:on("right-click", ".members table-row", function(event)
    local member = event.item
    state.set("guild-choice.chosen.member", member.number)
    local entries = {}
    if member["is-online"] then
        table.insert(entries, { id = "message", tr = "guild.do.message" })
        table.insert(entries, "-")
    end
    for _, deed in deeds do
        if member.may[deed] then
            table.insert(entries, { id = deed, tr = "guild.do." .. deed })
        end
    end
    if entries[#entries] == "-" then
        table.remove(entries)
    end
    if #entries == 0 then
        return
    end
    ui.menu(entries, function(id)
        if id == "message" then
            chat.open_private(member.name)
        else
            ask(id)
        end
    end)
end)
