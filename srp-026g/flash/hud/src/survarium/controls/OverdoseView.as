package survarium.controls
{
   import flash.display.BlendMode;
   import flash.display.GradientType;
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.Matrix;
   import flash.utils.getTimer;

   // The overdose (docs/notes/medicines.md, "The overdose's look"): while the painkiller's relief
   // and the Black Market Medkit's run at once, the view pulses with a heartbeat: a dark tunnel
   // that narrows as the overlap goes on and squeezes at each beat, and a harsh glare in its
   // middle that flares with each beat (the owner, 2026-12-10: "strong and debilitating"). The exe
   // (patch 94) tells each beat, root.srp_overdose(level: 0 at the overlap's start, 1 at 5 s and
   // after), and the end, root.srp_overdose_end; between beats the movie draws the beat's fall
   // itself. On the stage below the hud's root, over the screen effects: the kits and the hud
   // stay over it, and hiding the interface leaves it.
   public class OverdoseView extends Sprite
   {
      // The strength, to tune by eye: how dark the tunnel's rim is (0 to 1), and how bright the
      // glare at a beat's peak at the overlap's full (0 to 1, added light).
      public static const DARK:Number = 0.96;

      public static const GLARE:Number = 0.5;

      // The tunnel's clear middle, a share of the screen's half size: at the overlap's start and
      // at its full; how much a beat squeezes it; its soft edge.
      public static const OPEN:Number = 0.62;

      public static const NARROW:Number = 0.16;

      public static const SQUEEZE:Number = 0.09;

      public static const SOFT:Number = 0.24;

      // How much a beat darkens the whole view at its peak.
      public static const BEAT_DIM:Number = 0.35;

      // A beat: its first thump and the second's delay and strength; how fast each fades (ms).
      public static const SECOND_MS:Number = 170;

      public static const SECOND:Number = 0.65;

      public static const FALL_MS:Number = 120;

      // No beat told for this long (a world that stopped): the view clears.
      public static const STALE_MS:int = 2000;

      protected var _tunnel:Shape = new Shape();

      protected var _glare:Shape = new Shape();

      protected var _width:Number = 1280;

      protected var _height:Number = 720;

      protected var _level:Number = 0;

      // The last beat's time (getTimer); NaN: no overdose.
      protected var _beat:Number = NaN;

      public function OverdoseView()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
         visible = false;
         this._glare.blendMode = BlendMode.ADD;
         addChild(this._glare);
         addChild(this._tunnel);
      }

      // A beat's strength `t` ms after it was told: the two thumps, each falling.
      public static function pulseAt(t:Number) : Number
      {
         var p:Number = 0;
         if(t >= 0)
         {
            p += Math.exp(-t / FALL_MS);
         }
         if(t >= SECOND_MS)
         {
            p += SECOND * Math.exp(-(t - SECOND_MS) / FALL_MS);
         }
         return Math.min(1,p);
      }

      // The tunnel's clear middle at `level` and a beat's `pulse`.
      public static function openAt(level:Number, pulse:Number) : Number
      {
         return Math.max(0.04,OPEN + (NARROW - OPEN) * level - SQUEEZE * pulse);
      }

      // The glare's peak at `level` and a beat's `pulse`.
      public static function glareAt(level:Number, pulse:Number) : Number
      {
         return GLARE * (0.4 + 0.6 * level) * (0.35 + 0.65 * pulse);
      }

      public function get on() : Boolean
      {
         return !isNaN(this._beat);
      }

      public function get level() : Number
      {
         return this._level;
      }

      // The screen's size in the stage's pixels.
      public function place(width:Number, height:Number) : void
      {
         if(width > 0 && height > 0)
         {
            this._width = width;
            this._height = height;
            this.update();
         }
      }

      // A heartbeat; now: the movie's clock (getTimer).
      public function beat(level:Number, now:Number = NaN) : void
      {
         if(isNaN(level))
         {
            return;
         }
         this._level = Math.max(0,Math.min(1,level));
         this._beat = isNaN(now) ? getTimer() : now;
         addEventListener(Event.ENTER_FRAME,this.onFrame);
         this.update(this._beat);
      }

      // The overlap is over (or the hud's reset): clear at once.
      public function end() : void
      {
         this._beat = NaN;
         this._level = 0;
         removeEventListener(Event.ENTER_FRAME,this.onFrame);
         this._tunnel.graphics.clear();
         this._glare.graphics.clear();
         visible = false;
      }

      protected function onFrame(e:Event) : void
      {
         this.update();
      }

      public function update(now:Number = NaN) : void
      {
         if(isNaN(this._beat))
         {
            return;
         }
         if(isNaN(now))
         {
            now = getTimer();
         }
         if(now - this._beat > STALE_MS)
         {
            this.end();
            return;
         }
         this.draw(pulseAt(now - this._beat));
         visible = true;
      }

      protected function draw(pulse:Number) : void
      {
         var open:Number = openAt(this._level,pulse);
         var glare:Number = glareAt(this._level,pulse);
         var box:Matrix = new Matrix();
         var g:Graphics = this._tunnel.graphics;
         var dim:Number = BEAT_DIM * pulse * (0.5 + 0.5 * this._level);
         // the tunnel: an ellipse of the screen's shape, clear in its middle, dark past its rim
         // (the corners past the gradient's end keep its last colour)
         box.createGradientBox(this._width * 1.1,this._height * 1.1,0,-this._width * 0.05,-this._height * 0.05);
         g.clear();
         g.beginGradientFill(GradientType.RADIAL,[0x050000,0x050000,0x050000],[dim,dim,DARK],
                             [0,int(255 * open),int(Math.min(255,255 * (open + SOFT)))],box);
         g.drawRect(0,0,this._width,this._height);
         g.endFill();
         // the glare: warm light added, strongest in the middle
         g = this._glare.graphics;
         g.clear();
         box.createGradientBox(this._width * 0.9,this._height * 1.2,0,this._width * 0.05,-this._height * 0.1);
         g.beginGradientFill(GradientType.RADIAL,[0xFFE8CC,0xFFE8CC,0xFFE8CC],[glare,glare * 0.7,glare * 0.25],
                             [0,120,255],box);
         g.drawRect(0,0,this._width,this._height);
         g.endFill();
      }
   }
}
