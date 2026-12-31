-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local notice = ui.window("notice")

notice:on("click", "button", client.cancel)
notice:on("cancel", "*", client.cancel)
notice:on("submit", "*", function()
    if not state.get("notice.waiting") then
        client.cancel()
    end
end)
