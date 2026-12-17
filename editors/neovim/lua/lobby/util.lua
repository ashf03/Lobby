local M = {}

function M.plugin_root()
  local src = debug.getinfo(1, "S").source
  if src:sub(1, 1) == "@" then
    src = src:sub(2)
  end
  -- lua/lobby/util.lua → editors/neovim
  return vim.fn.fnamemodify(src, ":p:h:h:h")
end

function M.bridge_script()
  return M.plugin_root() .. "/bridge/dist/main.cjs"
end

function M.workspace_path(bufnr)
  bufnr = bufnr or 0
  local name = vim.api.nvim_buf_get_name(bufnr)
  if name == "" or name:match("^%w+://") then
    return nil
  end
  local abs = vim.fn.fnamemodify(name, ":p")
  local root = vim.fn.getcwd()
  if vim.startswith(abs, root) then
    local rel = abs:sub(#root + 2)
    return rel:gsub("\\", "/")
  end
  -- try git root
  local git = vim.fn.systemlist({ "git", "-C", vim.fn.fnamemodify(abs, ":h"), "rev-parse", "--show-toplevel" })[1]
  if git and git ~= "" and not git:match("^fatal") and vim.startswith(abs, git) then
    return abs:sub(#git + 2):gsub("\\", "/")
  end
  return nil
end

function M.buffer_text(bufnr)
  bufnr = bufnr or 0
  local lines = vim.api.nvim_buf_get_lines(bufnr, 0, -1, false)
  return table.concat(lines, "\n")
end

function M.set_buffer_text(bufnr, text)
  local lines
  if text == "" then
    lines = { "" }
  else
    lines = vim.split(text, "\n", { plain = true })
  end
  vim.api.nvim_buf_set_lines(bufnr, 0, -1, false, lines)
end

function M.notify(msg, level)
  vim.notify(msg, level or vim.log.levels.INFO, { title = "Lobby" })
end

return M
