-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

ui.window("lobby"):on("click", "#open-calendar", function()
    ui.window("event-calendar"):open()
end)
