package
{
   import survarium.buttons.ButtonIconCenter;

   public dynamic class SrvSellerTabIL extends ButtonIconCenter
   {
      public function SrvSellerTabIL()
      {
         super();
         addFrameScript(9,stop,19,stop,29,stop,39,stop,49,stop,59,stop,69,stop,79,stop);
         constraintsDisabled = true;
         mouseChildren = false;
         // Scaleform hit tests the painted pixels. The emblem and the dark
         // metal can both be transparent, including the corners of a tab.
         graphics.beginFill(0,.01);
         graphics.drawRect(0,0,95,42);
         graphics.endFill();
      }

      override protected function draw() : void
      {
         super.draw();
         if(!icon) return;
         // Each icon shares the same 36 x 30 registration cell. Its visible
         // pixels change with the timeline frame, the centre must stay fixed.
         icon.x = 29.5;
         icon.y = 6;
      }
   }
}
