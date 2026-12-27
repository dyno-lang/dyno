" Vim syntax file
" Language: Dyno
" The words come from editors/vscode/syntaxes/dyno.tmLanguage.json. Change both.

if exists('b:current_syntax')
  finish
endif

let s:save_cpo = &cpo
set cpo&vim

syn case match

" Of two matches that start at the same place, Vim takes the last one here.
syn match dynoOperator "->\|=>\|\.\.=\|\.\.\|==\|!=\|<=\|>=\|&&\|||\|[-+*/%<>=!?^]"
syn match dynoCall "\<[a-z_]\w*(\@="
syn match dynoConstant "\<\u[A-Z0-9_]*\>"
syn match dynoTypeName "\<\u[A-Za-z0-9]*\l[A-Za-z0-9]*\>"

syn match dynoBuiltin "\<\%(print\|panic\|now\|sleep\|abs\|min\|max\|sqrt\|exp\|ln\|floor\|ceil\|round\)(\@="
syn match dynoBuiltin "\<\%(sin\|cos\|tan\|asin\|acos\|atan\|atan2\|some\|ok\|err\|sent\|all_sent\|age\)(\@="
syn match dynoBuiltin "\<\%(program_ends\|program_crashes\|read_file\|read_bytes\|write_file\|write_bytes\)(\@="
syn match dynoBuiltin "\<\%(append_file\|file_exists\|written\|udp_open\|tcp_connect\|tcp_listen\)(\@="
syn match dynoBuiltin "\<\%(serial_open\|sent_to\|int\|float\|f32\)(\@="
syn match dynoType "\<\%(int\|float\|bool\|str\|point\|[iu]\%(8\|16\|32\|64\)\|f32\|f64\)\>\%(\s*(\)\@!"

syn keyword dynoConditional if else match
syn keyword dynoRepeat while for in every
syn keyword dynoStatement return break continue within together fail assert given after
syn keyword dynoDeclaration let var const struct enum type machine use unit frame on never
syn keyword dynoModifier motor sensor extern export columns parallel arena mut own when off fresh
syn keyword dynoWordOperator to
syn keyword dynoBoolean true false
syn keyword dynoNone none

" Words that only mean something in one place.
syn match dynoDeclaration "^setting\%(\s\+[a-z_]\w*\s*[:=]\)\@="
syn match dynoDeclaration "^\s*test\%(\s*\"\)\@="
syn match dynoModifier "^\s\+topic\%(\s\+\"\)\@="

" fn name, fn Type.name, and fn(...) as a type.
syn keyword dynoFn fn nextgroup=dynoFunction,dynoReceiver skipwhite
syn match dynoFunction "[A-Za-z_]\w*" contained
syn match dynoReceiver "\u[A-Za-z0-9]*\.\@=" contained nextgroup=dynoMethod
syn match dynoMethod "\.[A-Za-z_]\w*"hs=s+1 contained

" A name after a dot is a field, also when it is one of the words above.
syn match dynoField "\.\@1<!\.[a-z_]\w*\>"hs=s+1
syn match dynoCall "\.\@1<!\.[a-z_]\w*(\@="hs=s+1

" A number, with its unit right behind it: 5cm, 0.2rad/s, 9.81m/s^2.
syn match dynoNumber "\<\d[0-9_]*\%(\.\d[0-9_]*\)\=\%(e[+-]\=\d\+\)\=" nextgroup=dynoUnit
syn match dynoNumber "\<0x[0-9a-fA-F_]\+\>\|\<0b[01_]\+\>"
syn match dynoUnit "\a\+\%(\^\d\+\)\=\%([*/]\a\+\%(\^\d\+\)\=\)*" contained

" A text ends on its line. Between { and } in it there is code.
syn region dynoString start=+"+ end=+"+ end=+$+ contains=dynoEscape,dynoEmbedded,@Spell
syn match dynoEscape "\\." contained
syn region dynoEmbedded matchgroup=dynoBrace start="{" end="}" end="$" contained contains=TOP,@Spell

syn keyword dynoTodo TODO FIXME XXX NOTE contained
syn match dynoComment "//.*$" contains=dynoTodo,@Spell

hi def link dynoOperator Operator
hi def link dynoWordOperator Operator
hi def link dynoCall Function
hi def link dynoFunction Function
hi def link dynoMethod Function
hi def link dynoBuiltin Function
hi def link dynoConstant Constant
hi def link dynoNone Constant
hi def link dynoBoolean Boolean
hi def link dynoTypeName Type
hi def link dynoReceiver Type
hi def link dynoType Type
hi def link dynoConditional Conditional
hi def link dynoRepeat Repeat
hi def link dynoStatement Statement
hi def link dynoDeclaration Keyword
hi def link dynoFn Keyword
hi def link dynoModifier StorageClass
hi def link dynoField Identifier
hi def link dynoNumber Number
hi def link dynoUnit Special
hi def link dynoString String
hi def link dynoEscape SpecialChar
hi def link dynoBrace Delimiter
hi def link dynoComment Comment
hi def link dynoTodo Todo

let b:current_syntax = 'dyno'

let &cpo = s:save_cpo
unlet s:save_cpo
