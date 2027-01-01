-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("kill-tracker")

window:on("click", ".hunted-prey", function()
    ui.window("prey"):open()
end)
