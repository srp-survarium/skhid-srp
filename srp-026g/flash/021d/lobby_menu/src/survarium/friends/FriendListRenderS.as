package survarium.friends
{
   import scaleform.clik.controls.ListItemRenderer;
   import survarium.controls.FixedTextDots;
   
   public class FriendListRenderS extends ListItemRenderer
   {
      
      public var name_tx:FixedTextDots;
      
      public function FriendListRenderS()
      {
         super();
      }
      
      override public function setData(param1:Object) : void
      {
         this.data = param1;
         invalidateData();
      }
      
      override protected function updateText() : void
      {
         if(!data)
         {
            return;
         }
         this.name_tx.text = data.name;
      }
   }
}

