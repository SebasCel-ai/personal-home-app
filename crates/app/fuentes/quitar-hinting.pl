# perl quitar-hinting.pl original.ttf [salida.ttf]
# Sin salida solo muestra las tablas. Con ella quita las del hinting y las
# instrucciones de cada letra. Lo demás queda igual.
use strict; my($f,$o)=@ARGV; open F,'<:raw',$f or die; local $/; my $d=<F>;
my($v,$n)=unpack 'Nn',$d; my %t; for(0..$n-1){my($t,$c,$of,$l)=unpack 'a4NNN',substr($d,12+16*$_,16); $t{$t}=substr($d,$of,$l)}
print "$f: ",join(' ',map{"$_:".length $t{$_}} sort keys %t),"\n"; exit unless $o;
my $long=unpack 'n',substr($t{head},50,2); my $ng=unpack 'n',substr($t{maxp},4,2);
my @loc=$long?unpack('N*',$t{loca}):map{$_*2}unpack('n*',$t{loca}); my($g,@nl)=('');
for my $i(0..$ng-1){ push @nl,length $g; my $x=substr($t{glyf},$loc[$i],$loc[$i+1]-$loc[$i]); next unless length $x;
 my $c=unpack 's>',$x; if($c>=0){ my $p=10+2*$c; my $il=unpack 'n',substr($x,$p,2); $x=substr($x,0,$p).pack('n',0).substr($x,$p+2+$il) }
 else { my $p=10; my $fl; do{ $fl=unpack 'n',substr($x,$p,2); substr($x,$p,2)=pack 'n',$fl&~0x100; $p+=4+($fl&1?4:2)+($fl&8?2:$fl&0x40?4:$fl&0x80?8:0) }while($fl&0x20); $x=substr($x,0,$p) }
 $x.="\0"x(-length($x)%4); $g.=$x } push @nl,length $g; $t{glyf}=$g; $t{loca}=pack 'N*',@nl; substr($t{head},50,2)=pack 'n',1;
delete @t{'fpgm','prep','cvt ','gasp','hdmx','LTSH','VDMX','DSIG','cvar'}; substr($t{maxp},14,12)=pack 'n6',1,0,0,0,0,0 ; substr($t{maxp},26,2)=pack 'n',0;
my @k=sort keys %t; my $m=@k; my $e=int(log($m)/log 2); my $out=pack 'Nnnnn',$v,$m,16*2**$e,$e,16*$m-16*2**$e; my $of=12+16*$m; my $body='';
sub cs{my $s=shift; $s.="\0"x(-length($s)%4); unpack '%32N*',$s} substr($t{head},8,4)="\0"x4;
for(@k){ $out.=pack 'a4NNN',$_,cs($t{$_}),$of+length $body,length $t{$_}; $body.=$t{$_}; $body.="\0"x(-length($body)%4) }
open O,'>:raw',$o; print O $out.$body;
