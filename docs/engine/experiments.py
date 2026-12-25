from math import *
import sys
c=299792458.0
def vel(p,m,c): return p/(m*sqrt(1+(p/(m*c))**2))
def KE(p,m,c): 
    g=sqrt(1+(p/(m*c))**2); return p*p/(m*(g+1))
def t1():
    print("1. everyday speed: relativistic vs Newtonian formula, m=1")
    for v in (1.,30.,1000.):
        p=v*1.0; k=KE(p,1.,c); n=p*p/2
        g=1/sqrt(1-(v/c)**2)
        print("  v",v,"K rel diff",(k-n)/n,"naive (g-1)mc^2 rel err",((g-1)*c*c-n)/n)
def lf(x,p,m,c,F,h,n):
    for _ in range(n):
        p+=h/2*F(x); x+=h*vel(p,m,c); p+=h/2*F(x)
    return x,p
def t2():
    print("2. relativistic oscillator, c=1,m=1,k=1,A=2: energy error leapfrog")
    F=lambda x:-x; E=lambda x,p:KE(p,1,1)+x*x/2
    prev=None
    for h in (.04,.02,.01):
        x,p=2.,0.;E0=E(x,p);w=0
        for i in range(int(2000/h)):
            x,p=lf(x,p,1.,1.,F,h,1); w=max(w,abs(E(x,p)/E0-1))
        print("  h",h,"max err over t=2000",w,"ratio",prev and prev/w); prev=w
def t3():
    print("3. ball dropped 10 m, Earth is a real body (G M m/r^2), two-body, no fixed g")
    G=6.6743e-11;M=5.9722e24;R=6.371e6;m=1.0
    # state: ball height relative to surface anchor, Earth displacement stored from its own start
    y,p,Y,P=10.,0.,0.,0.; h=1e-4; t=0
    def f(y,Y): return -G*M*m/(R+y-Y)**2
    U=lambda s: G*M*m*s/(R*(R+s))  # U(s)-U(0), exact, no cancellation
    E0=U(y);n=0
    while y-Y>0:
        p+=h/2*f(y,Y);P-=h/2*f(y,Y); y+=h*p/m;Y+=h*P/M; p+=h/2*f(y,Y);P-=h/2*f(y,Y); n+=1
    E=p*p/2/m+P*P/2/M+U(y-Y)
    print("  p_ball",p,"p_ball+p_earth",p+P,"Earth moved",Y,"energy rel err",E/E0-1)
    print("  naive U=-GMm/r difference err", (-G*M*m/(R+10)+G*M*m/R)/U(10.)-1)
    print("  g at surface",G*M/R**2,"change over 10 m rel",(R/(R+10))**2-1)
def boost(t,x,v,c):
    g=1/sqrt(1-v*v/c/c); return g*(t-v*x/c/c),g*(x-v*t)
def t4():
    print("4. same experiment integrated in two frames (charge in uniform E, c=1, boost 0.8 along E)")
    # E along x is unchanged by a boost along x. Start: S t=0,x=0,u=0.
    v=.8;prev=None
    g=1/sqrt(1-v*v)
    for h in (.1,.05,.025):
        # S frame
        N=int(round(3/h)); x,p=lf(0.,0.,1.,1.,lambda x:1.,h,N); t=N*h
        # S' : start p'=-g v; run and find proper-time-matched event: use p: invariant check of hyperbola x^2-t^2 about its centre
        N2=int(round(6/h)); x2,p2=lf(0.,-g*v,1.,1.,lambda x:1.,h,N2); t2=N2*h
        # map S' final event back to S, compare with the exact S worldline x=sqrt(1+t^2)-1
        tb,xb=boost(t2,x2,-v,1.)
        e1=abs(x-(sqrt(1+t*t)-1)); e2=abs(xb-(sqrt(1+tb*tb)-1))
        print("  h",h,"error in S",e1,"error via S'",e2,"ratios",prev and (prev[0]/e1,prev[1]/e2)); prev=(e1,e2)
def t5():
    print("5. observer slices: rod of proper length 1 at rest in S, viewed at v=.6,.9")
    for v in (.6,.9):
        # ends x=0,1 static in S; S' slice at t'=0
        t_of=lambda x: v*x; a=boost(t_of(0.),0.,v,1.)[1]; b=boost(t_of(1.),1.,v,1.)[1]
        print("  v",v,"measured",b-a,"L/gamma",sqrt(1-v*v),"solver time needed ahead for far end",t_of(1.))
def orbit(meth,h,T):
    x,y,px,py=1.,0.,0.,1.2; acc=lambda x,y:(lambda r3:(-x/r3,-y/r3))((x*x+y*y)**1.5)
    E=lambda:(px*px+py*py)/2-1/sqrt(x*x+y*y); L=lambda:x*py-y*px
    E0,L0=E(),L(); wE=0; end=0
    for i in range(int(T/h)):
        if meth=='lf':
            a=acc(x,y);px+=h/2*a[0];py+=h/2*a[1];x+=h*px;y+=h*py;a=acc(x,y);px+=h/2*a[0];py+=h/2*a[1]
        elif meth=='euler':
            a=acc(x,y);x,y,px,py=x+h*px,y+h*py,px+h*a[0],py+h*a[1]
        else:
            def f(s): a=acc(s[0],s[1]);return (s[2],s[3],a[0],a[1])
            s=(x,y,px,py);k1=f(s);k2=f([u+h/2*k for u,k in zip(s,k1)]);k3=f([u+h/2*k for u,k in zip(s,k2)]);k4=f([u+h*k for u,k in zip(s,k3)])
            x,y,px,py=[u+h/6*(a+2*b+2*c_+d) for u,a,b,c_,d in zip(s,k1,k2,k3,k4)]
        wE=max(wE,abs(E()/E0-1))
    return wE,abs(E()/E0-1),abs(L()/L0-1)
def t6():
    print("6. orbit e=0.44, h=0.05, t=20000 (about 1300 orbits): max energy err, final energy err, final ang. mom. err")
    for m in ('lf','rk4'): print("  ",m,orbit(m,.05,20000))
    print("   euler, t=200",orbit('euler',.05,200))
def t7():
    print("7. charge in B: speed error after 1e6 steps, omega h=0.1; Boris vs leapfrog-ish Euler")
    vx,vy=1.,0.; t=.05; s=2*t/(1+t*t)
    for _ in range(1000000):
        ax=vx+vy*t; ay=vy-vx*t; vx+=ay*s; vy-=ax*s
    print("   Boris",hypot(vx,vy)-1)
    vx,vy=1.,0.
    for _ in range(1000): vx,vy=vx+.1*vy,vy-.1*vx
    print("   explicit Euler, 1000 steps",hypot(vx,vy)-1)
def t8():
    print("8. friction ledger: book on free table; heat computed from f*slip, never from the lost K")
    m,M,mu,g=1.,3.,.3,9.8; p,P=5.,0.; n=m*g; f=mu*n; h=1/240; K0=p*p/2/m; Q=0;t=0
    for V in (0.,100.):
        p,P=m*(5+V),M*V;K=lambda:p*p/2/m+P*P/2/M;K0=K();p0=p+P;Q=0
        while True:
            s0=p/m-P/M
            tstop=s0/(f/m+f/M); dt=min(h,tstop)
            p-=f*dt;P+=f*dt;s1=p/m-P/M;Q+=f*(s0+s1)/2*dt
            if dt==tstop: break
        print("   observer V",V,"dK",K()-K0,"heat",Q,"balance",K()-K0+Q,"momentum change",p+P-p0)
def t9():
    print("9. c=1 elastic head-on collision, m 1 and 3: Newton rule vs 4-momentum rule")
    m1,m2=1.,3.;u1,u2=.8,-.5
    G=lambda u:1/sqrt(1-u*u); E=G(u1)*m1+G(u2)*m2;p=G(u1)*m1*u1+G(u2)*m2*u2
    V=p/E  # centre of momentum frame
    f=lambda u:(u-V)/(1-u*V); b=lambda u:(u+V)/(1+u*V)
    w1,w2=b(-f(u1)),b(-f(u2))
    print("   4-mom: dE",G(w1)*m1+G(w2)*m2-E,"dp",G(w1)*m1*w1+G(w2)*m2*w2-p)
    vc=(m1*u1+m2*u2)/(m1+m2);n1,n2=2*vc-u1,2*vc-u2
    print("   Newton rule applied: speeds",n1,n2, "dE",(G(n1)*m1+G(n2)*m2-E) if abs(n1)<1 else "faster than light")
for n in (sys.argv[1:] or ["t%d" % i for i in range(1, 10)]): globals()[n]()
