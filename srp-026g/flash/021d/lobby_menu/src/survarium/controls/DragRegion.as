package survarium.controls
{
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.events.DragEvent;
   import survarium.paperdoll.PaperDoll;
   
   public class DragRegion extends DragSlot
   {
      
      protected static var _playerProfile:PlayerProfile;
      
      public function DragRegion()
      {
         super();
      }
      
      public static function set playerProfile(param1:PlayerProfile) : void
      {
         _playerProfile = param1;
      }
      
      override public function handleDropEvent(param1:DragEvent) : Boolean
      {
         var _loc6_:Array = null;
         var _loc2_:Object = param1.dragData;
         var _loc3_:PaperDoll = _playerProfile.profileItems;
         var _loc4_:PlayerProfile = _playerProfile;
         var _loc5_:int = _loc3_.getSlot(_loc2_);
         if(param1.dragTarget is SrvInventoryItem)
         {
            if(_loc5_ != -1)
            {
               if(_loc2_.is_stack)
               {
                  return false;
               }
               _loc6_ = [{
                  "profile":_loc4_.profileId,
                  "id":_loc2_.id,
                  "dict_id":_loc2_.dictId,
                  "sourceSlot":100,
                  "targetSlot":_loc5_,
                  "count":1
               }];
               _loc4_._relocateFunction(_loc6_);
            }
         }
         return false;
      }
   }
}

