-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("party-hunt")

local function open_menu()
    local party = state.get("analysers.party") or {}
    local is_current = party["is-current"] == true
    local leads = party["is-leader"] == true
    local by_leader = party["by-leader"] == true
    ui.menu({
        {
            id = "reset",
            tr = if is_current then "analysers.party.reset" else "analysers.party.reset-last",
            disabled = is_current and not leads,
        },
        "-",
        { id = "leader", tr = "analysers.party.use-leader", checked = by_leader, disabled = not leads },
        { id = "market", tr = "analysers.party.use-market", checked = not by_leader, disabled = not leads },
    }, function(id)
        if id == "reset" then
            game.reset_party_hunt()
        else
            game.price_by_leader(id == "leader")
        end
    end)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)
