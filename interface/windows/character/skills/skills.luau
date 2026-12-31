-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local skills = ui.window("skills")

-- ASSUMED(15.40): the official client opens the Cyclopedia; until it exists, the line is only written in the log.
skills:on("click", "skill-line", function(event)
    if event.item then
        print(event.item.id .. ": " .. event.item.level)
    end
end)
