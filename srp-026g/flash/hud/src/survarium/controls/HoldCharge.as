package survarium.controls
{
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.events.Event;
   import flash.geom.Rectangle;
   import survarium.constants.Colors;

   // A key's hold charging (exe patch 258, docs/notes/quick-slots.md "Tap and hold"): while a key
   // with a hold binding is down the exe tells the hud how much of the hold time has gone
   // (root.srp_hold_charge(place, permille): 1..999 charging, 1000 the hold fired, 0 none), and this
   // draws it in the hud's blue, from 30 % to full strength: on the quick cell of what the hold will
   // fire (`cell`: its frame, inside the cell, and a bar filling along its top; never the cell of the
   // key's own action) or round the crosshair (a hold with no cell: a ring filling clockwise from the
   // top). A fired hold flashes once, light blue, over FLASH_FRAMES
   // frames and is gone; a press that ends without one is just gone. The exe has the time and the
   // key: nothing here counts either. One is drawn at most.
   public class HoldCharge extends Shape
   {
      public static const NAME:String = "srpHoldCharge";

      // The exe's place for the crosshair: the one past the six quick slots.
      public static const CROSSHAIR:uint = 6;

      // The exe's charge of a hold that fired.
      public static const FIRED:uint = 1000;

      public static const FLASH_FRAMES:int = 12;

      public static const RADIUS:Number = 15;

      private static const DIM:Number = 0.3;

      private var _cell:Rectangle = null;

      // The charge drawn (0 none) and the flash's frames left (0 no flash).
      public var permille:uint = 0;

      public var flash:int = 0;

      public function HoldCharge()
      {
         super();
         name = NAME;
      }

      // The charge on `cell` (a quick slot's, in the parent's space), or round the origin (null).
      public function show(cell:Rectangle, permille:uint) : void
      {
         if(permille >= FIRED)
         {
            _cell = cell;
            this.permille = 0;
            if(flash == 0)
            {
               addEventListener(Event.ENTER_FRAME,this.onFlash);
            }
            flash = FLASH_FRAMES;
            this.draw();
            return;
         }
         if(flash > 0)
         {
            // a flash ends itself; a new press takes its place
            if(permille == 0)
            {
               return;
            }
            this.endFlash();
         }
         _cell = cell;
         this.permille = permille;
         this.draw();
      }

      private function onFlash(e:Event) : void
      {
         flash--;
         if(flash <= 0)
         {
            this.endFlash();
         }
         this.draw();
      }

      private function endFlash() : void
      {
         flash = 0;
         removeEventListener(Event.ENTER_FRAME,this.onFlash);
      }

      private function draw() : void
      {
         var g:Graphics = graphics;
         g.clear();
         if(flash == 0 && permille == 0)
         {
            return;
         }
         var part:Number = flash > 0 ? 1 : permille / FIRED;
         var strength:Number = flash > 0 ? flash / FLASH_FRAMES : DIM + (1 - DIM) * part;
         var colour:uint = flash > 0 ? Colors.SPEED_BOOST : Colors.HUD_BLUE;
         if(_cell != null)
         {
            g.lineStyle(2,colour,strength,true);
            g.drawRect(_cell.x + 1,_cell.y + 1,_cell.width - 2,_cell.height - 2);
            g.lineStyle();
            g.beginFill(colour,strength);
            g.drawRect(_cell.x + 2,_cell.y + 2,(_cell.width - 4) * part,3);
            g.endFill();
            return;
         }
         g.lineStyle(2,colour,flash > 0 ? strength * DIM : DIM);
         g.drawCircle(0,0,RADIUS);
         g.lineStyle(2,colour,strength);
         var steps:int = Math.max(1,Math.ceil(part * 48));
         g.moveTo(0,-RADIUS);
         for(var i:int = 1; i <= steps; i++)
         {
            var angle:Number = -Math.PI / 2 + 2 * Math.PI * part * i / steps;
            g.lineTo(RADIUS * Math.cos(angle),RADIUS * Math.sin(angle));
         }
         g.lineStyle();
      }
   }
}
