-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local bar = ui.window("status-bar")
local COMPACT = "layout.status-bar.compact"

bar:on("right-click", ".vitals", function()
    ui.menu({
        { id = "plain", tr = "status-bar.plain" },
        { id = "compact", tr = "status-bar.compact" },
    }, function(id)
        state.set(COMPACT, id == "compact")
    end)
end)
