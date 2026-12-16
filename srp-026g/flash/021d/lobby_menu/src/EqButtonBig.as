package
{
   import survarium.buttons.ButtonClick;

   public dynamic class EqButtonBig extends ButtonClick
   {
      public function EqButtonBig()
      {
         super();
         // ItemControlPanel measures the original five columns before it
         // distributes the visible actions evenly across the available width.
         width = 108;
         addFrameScript(3,stop,7,stop,11,stop,21,stop);
      }
   }
}
